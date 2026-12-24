package de.hugin.app

import android.content.ContentResolver
import android.net.Uri
import de.hugin.bridge.PlanFilePreview
import de.hugin.bridge.checkPlanFile
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.time.LocalDate
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

sealed interface PlanImportState {
    data object Idle : PlanImportState

    data object Working : PlanImportState

    /** The picked file has no fault. */
    class Checked(val preview: PlanFilePreview, val file: ByteArray) : PlanImportState

    data object Done : PlanImportState

    data class Failed(val error: Exception) : PlanImportState
}

/** Far more than any plan. The rest of a larger file is not read, and what there is has a fault. */
private const val MOST_BYTES = 4 * 1024 * 1024

/**
 * Imports a training plan from a file picked in the system file picker. Lives as long as the app,
 * so that a picked file is still there when its screen is left or turned.
 */
class PlanImport(private val core: Core, private val resolver: ContentResolver) {
    private val scope = MainScope()
    private val _state = MutableStateFlow<PlanImportState>(PlanImportState.Idle)
    val state: StateFlow<PlanImportState> = _state

    /** Checks the picked file, without changing anything. */
    fun open(from: Uri) = run {
        withContext(Dispatchers.IO) {
            val file = read(from)
            PlanImportState.Checked(checkPlanFile(file), file)
        }
    }

    /** Replaces the plan with the checked one. */
    fun import() {
        val checked = _state.value as? PlanImportState.Checked ?: return
        run {
            core.write { it.importPlan(checked.file, LocalDate.now()) }
            PlanImportState.Done
        }
    }

    /** Gives up the picked file, or forgets how the last import ended. */
    fun clear() {
        if (_state.value != PlanImportState.Working) _state.value = PlanImportState.Idle
    }

    private fun run(work: suspend () -> PlanImportState) {
        if (_state.value == PlanImportState.Working) return
        _state.value = PlanImportState.Working
        scope.launch {
            _state.value =
                try {
                    work()
                } catch (e: Exception) {
                    // Any kind can come out of the app that provides the file.
                    PlanImportState.Failed(e)
                }
        }
    }

    private fun read(from: Uri): ByteArray {
        val file = ByteArrayOutputStream()
        val part = ByteArray(DEFAULT_BUFFER_SIZE)
        val input = resolver.openInputStream(from) ?: throw IOException()
        input.use {
            while (file.size() < MOST_BYTES) {
                val length = it.read(part)
                if (length < 0) break
                file.write(part, 0, length)
            }
        }
        return file.toByteArray()
    }
}
