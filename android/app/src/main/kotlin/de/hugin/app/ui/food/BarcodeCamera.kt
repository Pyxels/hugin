package de.hugin.app.ui.food

import android.util.Size
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.theme.CameraView
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.asExecutor
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.isActive
import zxingcpp.BarcodeReader

/** What shops scan. Every other code would only be read by mistake. */
private val Formats =
    setOf(
        BarcodeReader.Format.EAN_13,
        BarcodeReader.Format.EAN_8,
        BarcodeReader.Format.UPC_A,
        BarcodeReader.Format.UPC_E,
    )

/** Enough for the thin bars of a small pack at arm's length. */
private val AnalysisSize = Size(1280, 720)

/** Reads barcodes with the camera. [onRead] gets every code it sees, again and again. */
@Composable
fun BarcodeCamera(onRead: (String) -> Unit) {
    val context = LocalContext.current
    val read by rememberUpdatedState(onRead)
    val analysis = remember {
        val size =
            ResolutionStrategy(
                AnalysisSize,
                ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER,
            )
        val selector = ResolutionSelector.Builder().setResolutionStrategy(size).build()
        ImageAnalysis.Builder().setResolutionSelector(selector).build()
    }
    LaunchedEffect(analysis) {
        analysis.analyze { code -> context.mainExecutor.execute { if (isActive) read(code) } }
        try {
            awaitCancellation()
        } finally {
            analysis.clearAnalyzer()
        }
    }
    CameraPicture(
        analysis,
        R.string.barcode_camera_broken,
        Modifier.fillMaxWidth().height(CameraView.height),
    ) {
        Box(
            Modifier.fillMaxSize(CameraView.FRAME_SHARE)
                .border(CameraView.frameLine, Palette.accent, MaterialTheme.shapes.small)
        )
    }
    CameraHint(stringResource(R.string.barcode_hint))
}

@Composable
fun CameraHint(text: String) {
    Text(
        text,
        Modifier.fillMaxWidth().padding(horizontal = Space.tight),
        color = Palette.muted,
        textAlign = TextAlign.Center,
        style = MaterialTheme.typography.bodySmall,
    )
}

/** Calls [onRead] for a code that two pictures in a row show, for one alone may be misread. */
private fun ImageAnalysis.analyze(onRead: (String) -> Unit) {
    val reader by lazy {
        BarcodeReader(
            BarcodeReader.Options(
                formats = Formats,
                tryHarder = true,
                tryRotate = true,
                tryDownscale = true,
            )
        )
    }
    var last: String? = null
    setAnalyzer(Dispatchers.Default.asExecutor()) { image ->
        val code = image.use { reader.read(it) }.firstNotNullOfOrNull { it.text }
        if (code != null && code == last) onRead(code)
        last = code
    }
}
