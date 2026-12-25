package de.hugin.app

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.AtomicFile
import androidx.compose.ui.geometry.Offset
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.time.OffsetDateTime
import java.time.format.DateTimeFormatter
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import org.json.JSONArray
import org.json.JSONObject

private const val REPORT = "report.json"
private const val PICTURE = "picture.png"
private const val BEST = 100
private val Id = DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss-SSS")

enum class ReportKind {
    Bug,
    Idea,
    Other,
}

/** A line drawn on a picture. Its points go from 0 to 1 across the picture and down. */
typealias Mark = List<Offset>

/** A feedback report. Its picture is a file beside it, without the [marks]. */
data class Report(
    val at: OffsetDateTime,
    val kind: ReportKind,
    val words: String,
    val screen: String,
    val steps: List<Step>,
    val app: String,
    val android: String,
    val device: String,
    val screenDp: String,
    val font: Float,
    val hasPicture: Boolean,
    val marks: List<Mark> = emptyList(),
) {
    val id: String = at.format(Id)

    fun toJson(): JSONObject =
        JSONObject()
            .put("at", at.toString())
            .put("kind", kind.name)
            .put("words", words)
            .put("screen", screen)
            .put(
                "steps",
                JSONArray(
                    steps.map { JSONObject().put("at", it.at.toString()).put("what", it.what) }
                ),
            )
            .put("app", app)
            .put("android", android)
            .put("device", device)
            .put("screenDp", screenDp)
            .put("font", font.toDouble())
            .put("hasPicture", hasPicture)
            .put(
                "marks",
                JSONArray(
                    marks.map { mark ->
                        JSONArray(mark.flatMap { listOf(it.x.toDouble(), it.y.toDouble()) })
                    }
                ),
            )
}

/** Only the time must be there: a field that came with a later version has a default. */
private fun report(json: JSONObject): Report {
    val steps = json.optJSONArray("steps") ?: JSONArray()
    val marks = json.optJSONArray("marks") ?: JSONArray()
    return Report(
        at = OffsetDateTime.parse(json.getString("at")),
        kind = ReportKind.entries.find { it.name == json.optString("kind") } ?: ReportKind.Other,
        words = json.optString("words"),
        screen = json.optString("screen"),
        steps =
            List(steps.length()) {
                val step = steps.getJSONObject(it)
                Step(OffsetDateTime.parse(step.getString("at")), step.getString("what"))
            },
        app = json.optString("app"),
        android = json.optString("android"),
        device = json.optString("device"),
        screenDp = json.optString("screenDp"),
        font = json.optDouble("font", 1.0).toFloat(),
        hasPicture = json.optBoolean("hasPicture"),
        marks =
            List(marks.length()) { at ->
                val mark = marks.getJSONArray(at)
                List(mark.length() / 2) {
                    Offset(mark.getDouble(2 * it).toFloat(), mark.getDouble(2 * it + 1).toFloat())
                }
            },
    )
}

/** The [reports] that can be read, the newest first, and how many others are [damaged]. */
data class StoredReports(val reports: List<Report>, val damaged: Int)

/**
 * The stored reports, a folder each in [folder]. Not for the main thread, and one call at a time.
 */
class Reports(private val folder: File) {
    fun all(): StoredReports {
        val (stored, unfinished) = folder.listFiles().orEmpty().partition { it.hasReport() }
        // The report comes after its picture: without it Android ended the app in between.
        unfinished.forEach { it.deleteRecursively() }
        val reports = stored.mapNotNull { read(it) }.sortedByDescending { it.at.toInstant() }
        return StoredReports(reports, stored.size - reports.size)
    }

    /** Until Android 10 an AtomicFile can be left with only its backup, which it then reads. */
    private fun File.hasReport() = resolve(REPORT).exists() || resolve("$REPORT.bak").exists()

    private fun read(from: File): Report? =
        runCatching {
                report(JSONObject(AtomicFile(from.resolve(REPORT)).readFully().decodeToString()))
            }
            .getOrNull()
            ?.takeIf { it.id == from.name }

    /** Stores a new report, or leaves nothing of it behind. */
    fun add(report: Report, picture: Bitmap?) {
        val to = folder.resolve(report.id)
        if (!to.mkdirs()) throw IOException()
        try {
            if (picture != null) to.resolve(PICTURE).outputStream().use { picture.writeTo(it) }
            write(report)
        } catch (e: IOException) {
            to.deleteRecursively()
            throw e
        }
    }

    /** Stores what was changed of a report, or leaves it as it was. */
    fun write(report: Report) {
        val file = AtomicFile(folder.resolve(report.id).resolve(REPORT))
        val out = file.startWrite()
        try {
            out.write(report.toJson().toString().encodeToByteArray())
            file.finishWrite(out)
        } catch (e: IOException) {
            file.failWrite(out)
            throw e
        }
    }

    /** One pixel of [every] so many, which is a power of two. Null when it cannot be read. */
    fun picture(id: String, every: Int = 1): Bitmap? {
        val options =
            BitmapFactory.Options().apply {
                inSampleSize = every
                inMutable = true
            }
        return BitmapFactory.decodeFile(folder.resolve(id).resolve(PICTURE).path, options)
    }

    fun delete(id: String) {
        if (!folder.resolve(id).deleteRecursively()) throw IOException()
    }

    fun deleteAll() {
        if (!folder.deleteRecursively()) throw IOException()
    }

    /**
     * Writes `reports.json` and for each report its picture as taken, and as [marked] if it has
     * marks.
     */
    fun zip(reports: List<Report>, to: OutputStream, marked: (Bitmap, List<Mark>) -> Unit) {
        ZipOutputStream(to.buffered()).use { zip ->
            val entries = JSONArray()
            for (report in reports) {
                val json = report.toJson()
                entries.put(json)
                val picture = if (report.hasPicture) picture(report.id) else null
                if (picture == null) continue
                json.put("picture", "${report.id}.png")
                zip.putNextEntry(ZipEntry("${report.id}.png"))
                folder.resolve(report.id).resolve(PICTURE).inputStream().use { it.copyTo(zip) }
                if (report.marks.isEmpty()) continue
                json.put("marked", "${report.id}-marked.png")
                zip.putNextEntry(ZipEntry("${report.id}-marked.png"))
                marked(picture, report.marks)
                picture.writeTo(zip)
            }
            zip.putNextEntry(ZipEntry("reports.json"))
            zip.write(entries.toString(2).encodeToByteArray())
        }
    }

    private fun Bitmap.writeTo(out: OutputStream) {
        if (!compress(Bitmap.CompressFormat.PNG, BEST, out)) throw IOException()
    }
}
