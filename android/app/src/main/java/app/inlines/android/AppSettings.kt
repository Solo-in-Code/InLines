// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/**
 * The app's own settings (the synchronization settings live in the core).
 * Screens read them as Compose state, so a change shows at once. Kept in
 * SharedPreferences: nothing here is secret.
 */
object AppSettings {
    enum class Appearance { SYSTEM, LIGHT, DARK }

    private lateinit var prefs: SharedPreferences

    /** Keep running with a notification, and start after the phone restarts. */
    var backgroundSync by mutableStateOf(true)
        private set
    var blockScreenshots by mutableStateOf(true)
        private set
    var appearance by mutableStateOf(Appearance.SYSTEM)
        private set

    fun init(context: Context) {
        if (::prefs.isInitialized) return
        prefs = context.applicationContext.getSharedPreferences("settings", Context.MODE_PRIVATE)
        backgroundSync = prefs.getBoolean("backgroundSync", true)
        blockScreenshots = prefs.getBoolean("blockScreenshots", true)
        appearance = runCatching { Appearance.valueOf(prefs.getString("appearance", null) ?: "") }
            .getOrDefault(Appearance.SYSTEM)
    }

    fun changeBackgroundSync(context: Context, v: Boolean) {
        backgroundSync = v
        prefs.edit().putBoolean("backgroundSync", v).apply()
        if (v) SyncService.start(context) else SyncService.stop(context)
    }

    fun changeBlockScreenshots(v: Boolean) {
        blockScreenshots = v
        prefs.edit().putBoolean("blockScreenshots", v).apply()
    }

    fun changeAppearance(v: Appearance) {
        appearance = v
        prefs.edit().putString("appearance", v.name).apply()
    }
}
