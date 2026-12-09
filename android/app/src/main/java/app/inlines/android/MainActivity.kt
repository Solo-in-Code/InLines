// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android

import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.LaunchedEffect
import app.inlines.android.ui.InLinesUi
import app.inlines.android.ui.appearanceIsDark

class MainActivity : ComponentActivity() {
    override fun attachBaseContext(base: Context) {
        super.attachBaseContext(AppLanguage.wrap(base))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        AppSettings.init(this)
        // Pairing codes and device IDs must not end up in screenshots or the
        // recent-apps preview (Settings → Block screenshots, on by default).
        applyScreenProtection(AppSettings.blockScreenshots)
        enableEdgeToEdge()
        val controller = requireNotNull(InLinesApplication.controller)
        controller.open()
        handle(intent)
        setContent {
            val dark = appearanceIsDark()
            val block = AppSettings.blockScreenshots
            LaunchedEffect(dark) {
                // Status and navigation bar icons follow Settings → Appearance.
                val style = if (dark) {
                    SystemBarStyle.dark(Color.TRANSPARENT)
                } else {
                    SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                }
                enableEdgeToEdge(style, style)
            }
            LaunchedEffect(block) { applyScreenProtection(block) }
            InLinesUi(controller)
        }
    }

    override fun onStart() {
        super.onStart()
        // Android only allows starting the background service while the app is visible
        // (or at boot); it does nothing when the setting is off or it already runs.
        SyncService.start(this)
    }

    private fun applyScreenProtection(on: Boolean) {
        if (on) {
            window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    private fun handle(intent: Intent?) {
        val uri = intent?.data ?: return
        if (uri.scheme == "inlines" && uri.host == "pair") {
            pendingInvite.value = uri.toString()
        }
    }

    companion object {
        /** Invitation opened from a link, confirmed in the UI before use. */
        val pendingInvite = kotlinx.coroutines.flow.MutableStateFlow<String?>(null)
    }
}
