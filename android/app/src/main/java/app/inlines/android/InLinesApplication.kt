// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android

import android.app.Application
import android.content.Context
import androidx.lifecycle.ProcessLifecycleOwner
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import java.util.concurrent.TimeUnit

class InLinesApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        AppSettings.init(this)
        val c = NodeController(this)
        controller = c
        ProcessLifecycleOwner.get().lifecycle.addObserver(c)
        SyncWorker.schedule(this)
    }

    companion object {
        @Volatile
        var controller: NodeController? = null
            private set
    }
}

/** Periodic background synchronization (Android allows every 15 minutes). */
class SyncWorker(ctx: Context, params: WorkerParameters) : CoroutineWorker(ctx, params) {
    override suspend fun doWork(): Result {
        val c = InLinesApplication.controller ?: return Result.success()
        return try {
            c.backgroundSync()
            Result.success()
        } catch (e: Exception) {
            Result.retry()
        }
    }

    companion object {
        fun schedule(ctx: Context) {
            val req = PeriodicWorkRequestBuilder<SyncWorker>(15, TimeUnit.MINUTES)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .build()
            WorkManager.getInstance(ctx).enqueueUniquePeriodicWork("inlines-sync", ExistingPeriodicWorkPolicy.KEEP, req)
        }
    }
}
