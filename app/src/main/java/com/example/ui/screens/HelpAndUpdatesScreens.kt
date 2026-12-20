package com.example.ui.screens

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Nightlight
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.example.BuildConfig
import com.example.ui.components.LunaPillButton
import com.example.ui.components.LunaScreenTopBar
import com.example.ui.components.LunaSectionCard
import com.example.ui.components.LunaTokens
import kotlinx.coroutines.delay

/**
 * Screen 01 — Splash Screen.
 * Brief, calm, reduced-motion-safe brand splash before entering onboarding or dashboard.
 */
@Composable
fun LunaSplashScreen(onFinished: () -> Unit) {
    LaunchedEffect(Unit) {
        delay(650)
        onFinished()
    }
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background),
        contentAlignment = Alignment.Center
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Box(
                modifier = Modifier
                    .size(84.dp)
                    .clip(CircleShape)
                    .background(MaterialTheme.colorScheme.primary),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Default.Nightlight,
                    contentDescription = "Luna Care logo",
                    tint = MaterialTheme.colorScheme.onPrimary,
                    modifier = Modifier.size(42.dp)
                )
            }
            Spacer(modifier = Modifier.height(18.dp))
            Text(
                text = "Luna Care",
                style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.SemiBold),
                color = MaterialTheme.colorScheme.onBackground
            )
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = "Women's health & menstrual wellness",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }
}

/**
 * Screen 21 — Help & Support.
 * Clear troubleshooting guidance without ever instructing users to disable Android security.
 */
@Composable
fun HelpSupportScreen(onBack: () -> Unit) {
    val context = LocalContext.current

    fun openUrl(url: String) {
        runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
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
                title = "Help & Support",
                subtitle = "Troubleshooting & guidance",
                onBack = onBack
            )
        }

        item {
            LunaSectionCard {
                Text("Troubleshooting", style = MaterialTheme.typography.titleMedium)
                HelpItem("Installation failure", "Confirm you downloaded LunaCare.apk from an official signed GitHub Release (not an .aab bundle or source archive) and that your device runs Android 7.0 (API 24) or newer.")
                HelpItem("Conflicting application signatures", "If you previously installed a debug build, back up any notes you want to keep, uninstall the debug build, and install the official signed release.")
                HelpItem("Insufficient storage", "Free at least 150 MB of device storage before installing or updating.")
                HelpItem("Application crashes", "Update to the latest verified release. If a crash persists, report your Android version and device model via GitHub Issues without sharing personal health details.")
                HelpItem("Login or PIN problems", "If you enabled a local PIN and forgot it, you can clear app storage from Android Settings > Apps > Luna Care (note: this removes local on-device records).")
                HelpItem("Notification permissions", "On Android 13+, allow notifications in Android Settings > Apps > Luna Care > Notifications so medication and cycle reminders can appear.")
                HelpItem("Application updates", "Check the Application Updates screen or the official GitHub Releases page for signed releases and verify SHA256SUMS.txt.")
            }
        }

        item {
            LunaSectionCard(containerColor = MaterialTheme.colorScheme.primaryContainer) {
                Text("Contact & Community Support", style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.primary)
                Text(
                    "Need help with a bug or installation issue? Open an issue on GitHub with your Android version and Luna Care version (${BuildConfig.VERSION_NAME}). Never attach private medical records or personal screenshots.",
                    style = MaterialTheme.typography.bodyMedium
                )
                Spacer(modifier = Modifier.height(6.dp))
                LunaPillButton(
                    text = "Open GitHub Support",
                    onClick = { openUrl("https://github.com/abrarjawadabir2/luna-care/issues") }
                )
            }
        }
    }
}

/**
 * Screen 22 — Application Updates.
 */
@Composable
fun AppUpdatesScreen(onBack: () -> Unit) {
    val context = LocalContext.current

    fun openUrl(url: String) {
        runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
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
                title = "Application Updates",
                subtitle = "Current version ${BuildConfig.VERSION_NAME} (Build ${BuildConfig.VERSION_CODE})",
                onBack = onBack
            )
        }

        item {
            LunaSectionCard(containerColor = MaterialTheme.colorScheme.primaryContainer) {
                Text("Installed Version", style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.primary)
                Text("Luna Care ${BuildConfig.VERSION_NAME} (versionCode ${BuildConfig.VERSION_CODE})", style = MaterialTheme.typography.titleSmall)
                Text(
                    "Official Android updates are distributed exclusively through verified GitHub Releases with SHA-256 checksums.",
                    style = MaterialTheme.typography.bodyMedium
                )
                Spacer(modifier = Modifier.height(6.dp))
                LunaPillButton(
                    text = "Check Official GitHub Releases",
                    onClick = { openUrl("https://github.com/abrarjawadabir2/luna-care/releases") }
                )
            }
        }

        item {
            LunaSectionCard {
                Text("How to Update Safely", style = MaterialTheme.typography.titleMedium)
                Text(
                    "1. Open the official Luna Care Releases page.\n" +
                    "2. Confirm the release notes state that LunaCare.apk is signed.\n" +
                    "3. Download LunaCare.apk and compare its SHA-256 hash against SHA256SUMS.txt.\n" +
                    "4. Open the installer from Downloads to update in place while preserving your local records.\n" +
                    "Never disable Android security protections to force an unverified install.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }
    }
}

@Composable
private fun HelpItem(title: String, detail: String) {
    Column(modifier = Modifier.padding(vertical = 4.dp)) {
        Text(title, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurface)
        Text(detail, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
