package de.hugin.app

import java.io.Serializable
import java.time.OffsetDateTime

private const val MOST_STEPS = 50

/**
 * A screen that is noted in the [Steps] by the name of its class, never with what it holds, such as
 * an id or a day. proguard-rules.pro keeps these names.
 */
interface Page : Serializable

/** What a write is about, for the [Steps]. */
enum class Subject {
    CheckIn,
    Claude,
    Coach,
    Data,
    Day,
    Food,
    Garmin,
    Habit,
    Plan,
    Product,
    Target,
    Weight,
    Other,
}

/** Something that happened at a time, in fixed words. */
data class Step(val at: OffsetDateTime, val what: String)

/**
 * The last steps in the app, for a feedback report: which screens were opened and what kind of
 * thing was written, never a value, a name or anything typed. Only in memory.
 */
class Steps {
    private val steps = ArrayDeque<Step>()
    private var isAppShown = false

    /** The one opened last. */
    @get:Synchronized
    var screen = ""
        private set

    @Synchronized fun last(): List<Step> = steps.toList()

    /** Also called again for a screen that is only turned. */
    @Synchronized
    fun opened(page: String) {
        if (page == screen) return
        screen = page
        add("opened: $page")
    }

    @Synchronized
    fun wrote(subject: Subject, isRefused: Boolean) =
        add((if (isRefused) "refused: " else "wrote: ") + words(subject.name))

    /** One step for all the requests of a sync. */
    @Synchronized
    fun wroteOverNetwork(subject: Subject, isRefused: Boolean) {
        val before = steps.lastOrNull()?.what
        wrote(subject, isRefused)
        if (steps.last().what == before) steps.removeLast()
    }

    @Synchronized
    fun appShown() {
        if (!isAppShown) add("app shown")
        isAppShown = true
    }

    @Synchronized
    fun appHidden() {
        isAppShown = false
        add("app hidden")
    }

    private fun add(what: String) {
        steps.addLast(Step(OffsetDateTime.now(), what))
        if (steps.size > MOST_STEPS) steps.removeFirst()
    }
}

/** "Health value" for HealthValue. */
fun Page.words(): String = words(javaClass.name.substringAfterLast('$'))

private fun words(name: String) =
    name.replace(Regex("(?<=[a-z])(?=[A-Z])"), " ").lowercase().replaceFirstChar(Char::uppercase)
