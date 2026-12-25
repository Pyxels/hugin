package de.hugin.app

import android.content.ContentResolver
import android.content.SharedPreferences
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.view.PixelCopy
import android.view.Window
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import androidx.core.graphics.createBitmap
import de.hugin.app.ui.feedback.drawMarks
import java.io.File
import java.io.IOException
import java.time.OffsetDateTime
import kotlin.coroutines.resume
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

private const val ON = "on"

/** How saving all reports as one file goes. */
enum class ZipState {
    Working,
    Done,
    Failed,
}

/**
 * The feedback button, the report that is being written and those that are stored, apart from the
 * data of the core. Lives as long as the app, so that a report is still there when its sheet was
 * hidden or the screen turned.
 */
class Feedback(
    files: File,
    private val settings: SharedPreferences,
    val steps: Steps,
    private val version: String,
) {
    private val scope = MainScope()
    private val stored = Reports(files.resolve("feedback"))
    // One after the other, for they share their files.
    private val disk = Dispatchers.IO.limitedParallelism(1)

    /** Whether the headers have the button. */
    var isOn by mutableStateOf(settings.getBoolean(ON, false))
        private set

    /** The newest first, null until they are read. */
    var reports by mutableStateOf<List<Report>?>(null)
        private set

    /** How many more are stored that cannot be read. */
    var damaged by mutableIntStateOf(0)
        private set

    /** What is being written, also while its sheet is hidden. */
    var draft by mutableStateOf<Report?>(null)

    /** That of the [draft], null when it could not be taken. */
    var picture by mutableStateOf<Bitmap?>(null)
        private set

    var isSheetOpen by mutableStateOf(false)
        private set

    var isSaving by mutableStateOf(false)
        private set

    var hasFailed by mutableStateOf(false)
        private set

    /** Whether the draft was saved or cancelled: the sheet closes and then calls [clear]. */
    var isDone by mutableStateOf(false)
        private set

    var zip by mutableStateOf<ZipState?>(null)
        private set

    private var isTaking = false

    init {
        scope.launch { show(withContext(disk) { stored.all() }) }
    }

    private fun show(all: StoredReports) {
        reports = all.reports
        damaged = all.damaged
    }

    fun turn(on: Boolean) {
        settings.edit { putBoolean(ON, on) }
        isOn = on
        if (!on) clear()
    }

    /**
     * Takes a new picture and opens the sheet. The kind, the words and whether to include the
     * picture stay from a sheet that was hidden.
     */
    fun open(window: Window) {
        if (isTaking || isSheetOpen || isSaving) return
        isTaking = true
        val before = draft
        val config = window.context.resources.configuration
        val new =
            Report(
                at = OffsetDateTime.now(),
                kind = before?.kind ?: ReportKind.Bug,
                words = before?.words.orEmpty(),
                screen = steps.screen,
                steps = steps.last(),
                app = version,
                android = Build.VERSION.RELEASE,
                device = "${Build.MANUFACTURER} ${Build.MODEL}",
                screenDp = "${config.screenWidthDp} x ${config.screenHeightDp}",
                font = config.fontScale,
                hasPicture = before?.hasPicture ?: true,
            )
        scope.launch {
            picture = window.picture()
            draft = new
            hasFailed = false
            isSheetOpen = true
            isTaking = false
        }
    }

    /** Not while it is saved, for that can fail. */
    fun hide() {
        if (!isSaving) isSheetOpen = false
    }

    fun cancel() {
        isDone = true
    }

    fun save() {
        val report = draft ?: return
        if (isSaving || isDone) return
        isSaving = true
        hasFailed = false
        val picture = picture.takeIf { report.hasPicture }
        val new =
            report.copy(
                words = report.words.trim(),
                hasPicture = picture != null,
                marks = if (picture == null) emptyList() else report.marks,
            )
        scope.launch {
            val isStored = change { it.add(new, picture) }
            isSaving = false
            if (isStored) isDone = true else hasFailed = true
        }
    }

    fun clear() {
        draft = null
        picture = null
        isSheetOpen = false
        isDone = false
        hasFailed = false
    }

    /** Whether it is stored. It also is when the screen that asked for it is left meanwhile. */
    suspend fun update(report: Report): Boolean = change { it.write(report) }

    suspend fun delete(id: String): Boolean = change { it.delete(id) }

    suspend fun deleteAll(): Boolean = change { it.deleteAll() }

    private suspend fun change(work: (Reports) -> Unit): Boolean =
        scope
            .async {
                val (isDone, all) =
                    withContext(disk) {
                        val isDone =
                            try {
                                work(stored)
                                true
                            } catch (_: IOException) {
                                false
                            }
                        isDone to stored.all()
                    }
                show(all)
                isDone
            }
            .await()

    /** The picture of a stored report without its marks, see [Reports.picture]. */
    suspend fun picture(id: String, every: Int = 1): Bitmap? =
        withContext(Dispatchers.IO) { stored.picture(id, every) }

    /** Writes all reports into the picked [document]. */
    fun saveAll(resolver: ContentResolver, document: Uri) {
        if (zip == ZipState.Working) return
        zip = ZipState.Working
        scope.launch {
            var isTouched = false
            zip =
                try {
                    withContext(disk) {
                        val out = resolver.openOutputStream(document, "wt") ?: throw IOException()
                        isTouched = true
                        stored.zip(stored.all().reports, out) { picture, marks ->
                            picture.drawMarks(marks)
                        }
                    }
                    ZipState.Done
                } catch (e: CancellationException) {
                    throw e
                } catch (_: Exception) {
                    // Any kind can come out of the app that provides the file.
                    resolver.deleteUnfinished(document, isTouched)
                    ZipState.Failed
                }
        }
    }

    /** Forgets how the last one ended. */
    fun forgetZip() {
        if (zip != ZipState.Working) zip = null
    }
}

/** What the window shows, without the sheets, dialogs and menus over it: they have their own. */
private suspend fun Window.picture(): Bitmap? {
    val view = decorView
    if (view.width == 0 || view.height == 0) return null
    val picture = createBitmap(view.width, view.height)
    val result = suspendCancellableCoroutine { copied ->
        try {
            PixelCopy.request(this, picture, { copied.resume(it) }, view.handler)
        } catch (_: IllegalArgumentException) {
            // The window has just gone.
            copied.resume(PixelCopy.ERROR_SOURCE_INVALID)
        }
    }
    return picture.takeIf { result == PixelCopy.SUCCESS }
}
