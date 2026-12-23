package de.hugin.app.ui.food

import android.util.Rational
import android.util.Size
import androidx.camera.compose.CameraXViewfinder
import androidx.camera.core.CameraSelector
import androidx.camera.core.CameraState
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.InitializationException
import androidx.camera.core.Preview
import androidx.camera.core.SurfaceRequest
import androidx.camera.core.UseCaseGroup
import androidx.camera.core.ViewPort
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.lifecycle.awaitInstance
import androidx.camera.viewfinder.core.ImplementationMode
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntSize
import androidx.lifecycle.Observer
import androidx.lifecycle.compose.LocalLifecycleOwner
import de.hugin.app.R
import de.hugin.app.ui.components.HuginCard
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

/**
 * The picture of the back camera, which runs while this and the app are shown. [onRead] gets every
 * code it sees, again and again.
 */
@Composable
fun BarcodeCamera(onRead: (String) -> Unit) {
    val context = LocalContext.current
    val view = LocalView.current
    val lifecycle = LocalLifecycleOwner.current
    val read by rememberUpdatedState(onRead)
    var surface by remember { mutableStateOf<SurfaceRequest?>(null) }
    var shown by remember { mutableStateOf(IntSize.Zero) }
    var isBroken by remember { mutableStateOf(false) }

    LaunchedEffect(lifecycle, shown) {
        if (shown == IntSize.Zero) return@LaunchedEffect
        val preview = Preview.Builder().build()
        preview.setSurfaceProvider { surface = it }
        val size =
            ResolutionStrategy(
                AnalysisSize,
                ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER,
            )
        val analysis =
            ImageAnalysis.Builder()
                .setResolutionSelector(
                    ResolutionSelector.Builder().setResolutionStrategy(size).build()
                )
                .build()
        analysis.analyze { code -> context.mainExecutor.execute { if (isActive) read(code) } }
        // Reads nothing that the picture on the screen does not show.
        val visible =
            ViewPort.Builder(Rational(shown.width, shown.height), view.display.rotation).build()
        val useCases =
            UseCaseGroup.Builder()
                .addUseCase(preview)
                .addUseCase(analysis)
                .setViewPort(visible)
                .build()
        var provider: ProcessCameraProvider? = null
        val observer = Observer<CameraState> { isBroken = it.error != null }
        try {
            provider = ProcessCameraProvider.awaitInstance(context)
            val camera =
                provider.bindToLifecycle(
                    lifecycle,
                    CameraSelector.DEFAULT_BACK_CAMERA,
                    useCases,
                )
            camera.cameraInfo.cameraState.observe(lifecycle, observer)
            try {
                awaitCancellation()
            } finally {
                camera.cameraInfo.cameraState.removeObserver(observer)
            }
        } catch (_: InitializationException) {
            isBroken = true
        } catch (_: IllegalArgumentException) {
            // There is no back camera.
            isBroken = true
        } finally {
            provider?.unbind(preview, analysis)
        }
    }

    if (isBroken) {
        HuginCard {
            Text(
                stringResource(R.string.barcode_camera_broken),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyLarge,
            )
        }
        return
    }
    Surface(
        Modifier.fillMaxWidth().height(CameraView.height).onSizeChanged { shown = it },
        shape = MaterialTheme.shapes.medium,
        color = Palette.text,
        shadowElevation = Space.lift,
    ) {
        Box(contentAlignment = Alignment.Center) {
            surface?.let {
                // The other mode draws over the round corners.
                CameraXViewfinder(it, Modifier.fillMaxSize(), ImplementationMode.EMBEDDED)
            }
            Box(
                Modifier.fillMaxSize(CameraView.FRAME_SHARE)
                    .border(CameraView.frameLine, Palette.accent, MaterialTheme.shapes.small)
            )
        }
    }
    Text(
        stringResource(R.string.barcode_hint),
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
