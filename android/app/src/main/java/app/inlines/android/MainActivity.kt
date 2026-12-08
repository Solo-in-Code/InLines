// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android

import android.content.Intent
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import app.inlines.android.ui.InLinesUi

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Pairing codes and device IDs must not end up in screenshots or
        // the recent-apps preview.
        window.setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)
        enableEdgeToEdge()
        val controller = requireNotNull(InLinesApplication.controller)
        controller.open()
        handle(intent)
        setContent { InLinesUi(controller) }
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
