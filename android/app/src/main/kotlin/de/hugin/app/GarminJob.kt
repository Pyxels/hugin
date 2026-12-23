package de.hugin.app

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import de.hugin.bridge.SyncTrigger
import kotlin.time.Duration
import kotlin.time.Duration.Companion.hours
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch

private const val JOB_ID = 1

/** How often Garmin is synced in the background. */
enum class SyncInterval(val period: Duration?) {
    Off(null),
    OneHour(1.hours),
    ThreeHours(3.hours),
    SixHours(6.hours),
    TwelveHours(12.hours),
}

/** The sync in the background. Android runs it with any network, also after a restart. */
class GarminJob : JobService() {
    private val scope = MainScope()

    override fun onStartJob(params: JobParameters): Boolean {
        val sync = (application as HuginApp).garmin.sync(SyncTrigger.BACKGROUND)
        scope.launch {
            sync.join()
            // Not to be repeated when it failed: the next one is soon enough.
            jobFinished(params, false)
        }
        return true
    }

    /** The network is gone or the time is up. The next sync goes on where this one stopped. */
    override fun onStopJob(params: JobParameters): Boolean {
        (application as HuginApp).garmin.stopInBackground()
        return false
    }

    companion object {
        /** Leaves a job of the same [interval] alone, for a new one would wait from the start. */
        fun schedule(context: Context, interval: SyncInterval) {
            val scheduler = context.getSystemService(JobScheduler::class.java)
            val period = interval.period?.inWholeMilliseconds
            if (period == null) {
                scheduler.cancel(JOB_ID)
            } else if (scheduler.getPendingJob(JOB_ID)?.intervalMillis != period) {
                scheduler.schedule(
                    JobInfo.Builder(JOB_ID, ComponentName(context, GarminJob::class.java))
                        .setPeriodic(period)
                        .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                        .setPersisted(true)
                        .build()
                )
            }
        }
    }
}
