package de.hugin.app

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract
import android.system.ErrnoException
import android.system.OsConstants
import de.hugin.bridge.BridgeException
import de.hugin.bridge.ImportPreview
import de.hugin.bridge.recogniseImport
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What the core needs to recognise a file. */
private const val START_BYTES = 64

sealed interface BackupState {
    data object Idle : BackupState

    data class Working(val step: BackupStep) : BackupState

    /** The picked file has a password. [checking] while the typed one is tried. */
    data class PasswordNeeded(val wrong: Boolean, val checking: Boolean) : BackupState

    /** The picked file can be imported. */
    data class Checked(val preview: ImportPreview) : BackupState

    data class Done(val step: BackupStep) : BackupState

    /** [fileLost] when the place chosen for an export no longer holds what it did. */
    data class Failed(val step: BackupStep, val error: Exception, val fileLost: Boolean) :
        BackupState
}

enum class BackupStep {
    Export,
    Check,
    Import,
    Undo,
}

/** Android ended the app while the file picker was open, and with it went the password. */
class ExportInterrupted : Exception()

/** An export failed for [cause] after it had overwritten the chosen place. */
private class FileLost(override val cause: Exception) : Exception(cause)

/**
 * Moves the bytes of an export or import between the core and the place picked in the system file
 * picker. Lives as long as the app, so that one goes on when its screen is left or turned.
 */
class Backup(private val core: Core, private val resolver: ContentResolver) {
    private val scope = MainScope()
    private val _state = MutableStateFlow<BackupState>(BackupState.Idle)
    val state: StateFlow<BackupState> = _state

    private val _replaced = Channel<Unit>(Channel.CONFLATED)
    /** Once after an import and after undoing one, for the settings came with it. */
    val replaced: Flow<Unit> = _replaced.receiveAsFlow()

    /** For the export whose place is being picked, empty for none. Never saved. */
    private var password: String? = null

    /** The last one started. They run one after the other, for they share their files. */
    private var job: Job? = null

    /** To call before the file picker opens. */
    fun prepareExport(password: String) {
        this.password = password
    }

    /** Exports to the picked place, null when the picker was left. */
    fun export(to: Uri?, today: LocalDate) {
        val password = password
        this.password = null
        if (to == null) return
        run(BackupStep.Export) {
            var incomplete = false
            try {
                // Never fall back to a file without the password the user has asked for.
                if (password == null) throw ExportInterrupted()
                val file = core.read { it.startExport(password, today) }
                copy(
                    { File(file).inputStream() },
                    { resolver.openOutputStream(to, "wt")?.also { incomplete = true } },
                )
                incomplete = false
                receive(to)
                core.write { it.finishExport(today) }
            } catch (e: Exception) {
                // The place can be an earlier export, which stays if nothing was written to it.
                val lost = incomplete || e is BridgeException.ExportNotWritten
                resolver.deleteUnfinished(to, isTouched = lost)
                throw if (lost) FileLost(e) else e
            }
            BackupState.Done(BackupStep.Export)
        }
    }

    /** Checks the picked file, without changing anything. */
    fun open(from: Uri) =
        run(BackupStep.Check) {
            withContext(Dispatchers.IO) { recogniseImport(resolver.start(from)) }
            core.read { it.beginTransfer() }
            receive(from)
            check(password = null)
        }

    fun unlock(password: String) {
        _state.value = BackupState.PasswordNeeded(wrong = false, checking = true)
        launch(BackupStep.Check) { check(password) }
    }

    fun import(today: LocalDate) =
        run(BackupStep.Import) {
            core.write { it.importChecked(today) }
            _replaced.trySend(Unit)
            BackupState.Done(BackupStep.Import)
        }

    fun undo(today: LocalDate) =
        run(BackupStep.Undo) {
            core.write { it.undoImport(today) }
            _replaced.trySend(Unit)
            BackupState.Done(BackupStep.Undo)
        }

    /** Gives up the picked file, also while its password is tried. */
    fun cancel() {
        _state.value = BackupState.Idle
        val running = job
        job = scope.launch {
            running?.cancelAndJoin()
            cleanUp()
        }
    }

    /** Forgets how the last export or import ended. */
    fun clear() {
        if (_state.value is BackupState.Done || _state.value is BackupState.Failed) {
            _state.value = BackupState.Idle
        }
    }

    private suspend fun check(password: String?): BackupState =
        try {
            BackupState.Checked(core.read { it.checkImport(password) })
        } catch (_: BridgeException.ImportPasswordNeeded) {
            BackupState.PasswordNeeded(wrong = false, checking = false)
        } catch (_: BridgeException.ImportWrongPassword) {
            BackupState.PasswordNeeded(wrong = true, checking = false)
        }

    private fun run(step: BackupStep, work: suspend () -> BackupState) {
        if (_state.value is BackupState.Working) return
        _state.value = BackupState.Working(step)
        launch(step, work)
    }

    private fun launch(step: BackupStep, work: suspend () -> BackupState) {
        val before = job
        job = scope.launch {
            before?.join()
            _state.value =
                try {
                    work().also { ensureActive() }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    // Any kind can come out of the app that provides the file.
                    cleanUp()
                    BackupState.Failed(
                        step,
                        when {
                            e.isNoSpace() -> BridgeException.NoSpace()
                            e is FileLost -> e.cause
                            else -> e
                        },
                        fileLost = e is FileLost,
                    )
                }
        }
    }

    private suspend fun receive(from: Uri) {
        val file = core.read { it.receivedFile() }
        copy({ resolver.openInputStream(from) }, { File(file).outputStream() })
    }

    private suspend fun copy(from: () -> InputStream?, to: () -> OutputStream?) =
        withContext(Dispatchers.IO) {
            val input = from() ?: throw IOException()
            input.use {
                val output = to() ?: throw IOException()
                output.use { input.copyTo(output) }
            }
        }

    private suspend fun cleanUp() {
        try {
            core.read { it.endTransfer() }
        } catch (_: BridgeException) {
            // The next start of the app deletes what is left.
        }
    }

    private fun Exception.isNoSpace() =
        generateSequence<Throwable>(this) { it.cause }
            .any { it is ErrnoException && it.errno == OsConstants.ENOSPC }
}

/** Up to [START_BYTES] from the start of a file. A provider may hand them over in pieces. */
private fun ContentResolver.start(of: Uri): ByteArray {
    val start = ByteArray(START_BYTES)
    var length = 0
    val input = openInputStream(of) ?: throw IOException()
    input.use {
        while (length < start.size) {
            val read = it.read(start, length, start.size - length)
            if (read < 0) break
            length += read
        }
    }
    return start.copyOf(length)
}

/**
 * Deletes a [document] from the file picker that did not get its content: when the app has written
 * to it, so that it [isTouched], or when the picker has just created it. One that cannot be read
 * counts as not empty.
 */
suspend fun ContentResolver.deleteUnfinished(document: Uri, isTouched: Boolean) {
    withContext(Dispatchers.IO) {
        runCatching {
            if (isTouched || start(document).isEmpty()) {
                DocumentsContract.deleteDocument(this@deleteUnfinished, document)
            }
        }
    }
}
