package de.hugin.app.ui.food

import android.util.Size
import androidx.camera.core.ImageCapture
import androidx.camera.core.ImageCaptureException
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.core.takePicture
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.theme.CameraView
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Little more than what is sent, so that small print stays sharp when it is scaled down. */
private val PhotoSize = Size(2048, 1536)

/** Takes one photo for Claude, ready to send. It is never stored. */
@Composable
fun PhotoScreen(
    title: String,
    hint: String,
    onBack: () -> Unit,
    onPhoto: (ByteArray) -> Unit,
) {
    val permission = rememberCameraPermission()
    val capture = remember {
        val size =
            ResolutionStrategy(
                PhotoSize,
                ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER,
            )
        ImageCapture.Builder()
            .setCaptureMode(ImageCapture.CAPTURE_MODE_MAXIMIZE_QUALITY)
            .setResolutionSelector(ResolutionSelector.Builder().setResolutionStrategy(size).build())
            .build()
    }
    var isOpen by remember { mutableStateOf(false) }
    var isTaking by remember { mutableStateOf(false) }
    var hasFailed by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    fun take() {
        if (isTaking) return
        isTaking = true
        scope.launch {
            try {
                val image = capture.takePicture()
                onPhoto(withContext(Dispatchers.Default) { image.use { it.asPhotoToSend() } })
            } catch (_: ImageCaptureException) {
                hasFailed = true
                isTaking = false
            }
        }
    }

    val picture =
        @Composable { modifier: Modifier ->
            if (permission.isGranted) {
                CameraPicture(
                    capture,
                    R.string.photo_camera_broken,
                    modifier,
                    onOpen = { isOpen = it },
                )
            } else {
                NoCameraPermission(R.string.photo_no_permission, permission)
            }
        }
    val shutter =
        @Composable {
            if (permission.isGranted) {
                CameraHint(hint)
                if (hasFailed) {
                    Text(
                        stringResource(R.string.photo_failed),
                        color = Palette.error,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                Button(
                    ::take,
                    Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
                    enabled = isOpen && !isTaking,
                ) {
                    Text(stringResource(R.string.photo_take))
                }
            }
        }
    Scaffold { padding ->
        BoxWithConstraints(Modifier.fillMaxSize().padding(padding).padding(Space.screen)) {
            val gap = Arrangement.spacedBy(Space.gap)
            if (maxWidth > maxHeight) {
                Row(horizontalArrangement = gap) {
                    Column(Modifier.weight(1f)) {
                        picture(Modifier.aspectRatio(1 / CameraView.PHOTO_ASPECT))
                    }
                    Column(
                        Modifier.weight(1f).fillMaxHeight().verticalScroll(rememberScrollState()),
                        verticalArrangement = gap,
                    ) {
                        SubHeader(title, onBack)
                        shutter()
                    }
                }
            } else {
                Column(verticalArrangement = gap) {
                    SubHeader(title, onBack)
                    Column(Modifier.weight(1f, fill = false)) {
                        picture(Modifier.aspectRatio(CameraView.PHOTO_ASPECT))
                    }
                    shutter()
                }
            }
        }
    }
}
