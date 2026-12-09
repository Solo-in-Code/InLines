// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android

import android.app.Activity
import android.app.LocaleManager
import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import android.os.Build
import android.os.LocaleList
import java.util.Locale

/**
 * The language of InLines only (Settings → Language), as in SaveKey.
 *
 * Android 13+ keeps a language per app, shared with Android Settings › Apps › InLines › Language.
 * Older Android versions don't, so InLines keeps the choice itself and every window and service
 * starts in it ([wrap] in attachBaseContext).
 */
object AppLanguage {
    /** The languages InLines is translated into: the same as SaveKey's (see i18n/). */
    val supported = listOf("en", "de", "es", "fr", "it", "nb", "nn", "pt-BR", "pt-PT")

    private const val PREFS = "settings"
    private const val KEY = "language"

    /** The chosen language tag, or null when InLines follows the phone. */
    fun chosen(context: Context): String? {
        val tag = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val locales = context.getSystemService(LocaleManager::class.java)?.applicationLocales
            if (locales == null || locales.isEmpty) null else locales[0].toLanguageTag()
        } else {
            context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, null)
        } ?: return null
        return supported.firstOrNull { it.equals(tag, ignoreCase = true) }
            ?: supported.firstOrNull { Locale.forLanguageTag(it).language == Locale.forLanguageTag(tag).language }
    }

    /** Switches InLines to [tag] (null = same as the phone) and redraws it in that language. */
    fun choose(activity: Activity, tag: String?) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            // Android redraws InLines in the new language by itself.
            activity.getSystemService(LocaleManager::class.java)?.applicationLocales =
                if (tag == null) LocaleList.getEmptyLocaleList() else LocaleList.forLanguageTags(tag)
            return
        }
        activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().apply {
            if (tag == null) remove(KEY) else putString(KEY, tag)
        }.apply()
        Locale.setDefault(if (tag == null) Resources.getSystem().configuration.locales[0] else Locale.forLanguageTag(tag))
        activity.recreate()
    }

    /** Before Android 13: [base] in the chosen language (call from attachBaseContext). */
    fun wrap(base: Context): Context {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) return base
        val tag = base.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, null) ?: return base
        val locale = Locale.forLanguageTag(tag)
        Locale.setDefault(locale)
        val config = Configuration(base.resources.configuration)
        config.setLocales(LocaleList(locale))
        return base.createConfigurationContext(config)
    }

    /** "Deutsch", "Português (Brasil)": each language in its own words. */
    fun displayName(tag: String): String {
        val locale = Locale.forLanguageTag(tag)
        return locale.getDisplayName(locale).replaceFirstChar { it.uppercase(locale) }
    }
}
