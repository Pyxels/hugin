package de.hugin.app

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.os.Build

/** The sync has the first. */
private const val FIRST_JOB_ID = 2

/**
 * Sends nothing itself. While it runs Android leaves the app its network when it is not visible,
 * which otherwise ends every connection after a few seconds. If its time is up, the request fails
 * like without a network.
 */
class ClaudeJob : JobService() {
    /** One that a killed app left behind has nothing to wait for. */
    override fun onStartJob(params: JobParameters): Boolean = params.jobId in underWay

    override fun onStopJob(params: JobParameters): Boolean = false

    companion object {
        /** The jobs of the requests that wait for an answer. */
        private val underWay = mutableSetOf<Int>()
        private var nextId = FIRST_JOB_ID

        /** Runs [request] at once, with a job for as long as it takes. On the main thread only. */
        suspend fun <T> during(context: Context, request: suspend () -> T): T {
            val scheduler = context.getSystemService(JobScheduler::class.java)
            val id = nextId++
            underWay += id
            val job =
                JobInfo.Builder(id, ComponentName(context, ClaudeJob::class.java))
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
            val plain = job.build()
            val isScheduled =
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                    scheduler.schedule(job.setExpedited(true).build()) ==
                        JobScheduler.RESULT_SUCCESS
            // An old Android, or too many in a short time.
            if (!isScheduled) scheduler.schedule(plain)
            return try {
                request()
            } finally {
                underWay -= id
                scheduler.cancel(id)
            }
        }
    }
}
