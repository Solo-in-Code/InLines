// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/**
 * Keeps InLines connected to the paired devices while the app is closed, so a
 * database saved on another device arrives here within seconds.
 *
 * Android only lets an app keep network connections open in the background
 * from a foreground service, which must show a notification. The type is
 * `connectedDevice` (connections to the user's other devices over the
 * network): unlike `dataSync` it has no daily time limit and may start when
 * the phone boots.
 */
class SyncService : Service() {
    private var scope: CoroutineScope? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun attachBaseContext(base: Context) {
        super.attachBaseContext(AppLanguage.wrap(base))
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        AppSettings.init(this)
        if (!AppSettings.backgroundSync) {
            stopSelf()
            return START_NOT_STICKY
        }
        try {
            ServiceCompat.startForeground(
                this, NOTIFICATION_ID, notification(this, null),
                if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE else 0,
            )
        } catch (e: Exception) {
            // Android refused (for example a restart while the app is in the background).
            Log.w(TAG, "cannot run in the foreground", e)
            stopSelf()
            return START_NOT_STICKY
        }
        val c = InLinesApplication.controller ?: run { stopSelf(); return START_NOT_STICKY }
        c.keepRunning(true)
        if (scope == null) {
            val s = CoroutineScope(SupervisorJob() + Dispatchers.Main)
            scope = s
            s.launch {
                c.state.map { st -> st.devices.count { it.connected } to st.devices.count { !it.paused } }
                    .distinctUntilChanged()
                    .collect { counts ->
                        val nm = getSystemService(NotificationManager::class.java)
                        runCatching { nm.notify(NOTIFICATION_ID, notification(this@SyncService, counts)) }
                    }
            }
        }
        return START_STICKY
    }

    override fun onDestroy() {
        scope?.cancel()
        scope = null
        InLinesApplication.controller?.keepRunning(false)
        super.onDestroy()
    }

    companion object {
        private const val TAG = "InLines"
        private const val CHANNEL = "background"
        private const val NOTIFICATION_ID = 1

        /** Start if the setting is on. Call it while the app is visible, or from [BootReceiver]. */
        fun start(context: Context) {
            AppSettings.init(context)
            if (!AppSettings.backgroundSync) return
            try {
                ContextCompat.startForegroundService(context, Intent(context, SyncService::class.java))
            } catch (e: Exception) {
                Log.w(TAG, "cannot start background synchronization", e)
            }
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, SyncService::class.java))
        }

        private fun notification(context: Context, counts: Pair<Int, Int>?): Notification {
            val nm = context.getSystemService(NotificationManager::class.java)
            if (Build.VERSION.SDK_INT >= 26 && nm.getNotificationChannel(CHANNEL) == null) {
                nm.createNotificationChannel(
                    NotificationChannel(CHANNEL, context.getString(R.string.notif_channel), NotificationManager.IMPORTANCE_LOW).apply {
                        description = context.getString(R.string.notif_channel_desc)
                        setShowBadge(false)
                    },
                )
            }
            val open = PendingIntent.getActivity(
                context, 0,
                Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            val text = when {
                counts == null || counts.second == 0 -> context.getString(R.string.notif_ready)
                counts.first == 0 -> context.getString(R.string.notif_waiting)
                else -> context.getString(R.string.notif_connected, counts.first, counts.second)
            }
            return NotificationCompat.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(context.getString(R.string.notif_title))
                .setContentText(text)
                .setContentIntent(open)
                .setOngoing(true)
                .setSilent(true)
                .setShowWhen(false)
                .setCategory(NotificationCompat.CATEGORY_SERVICE)
                .setPriority(NotificationCompat.PRIORITY_LOW)
                .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
                .build()
        }
    }
}

/** Starts background synchronization after the phone restarts or InLines is updated. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED -> SyncService.start(context)
        }
    }
}
