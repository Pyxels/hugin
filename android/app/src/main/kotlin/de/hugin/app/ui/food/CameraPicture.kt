package de.hugin.app.ui.food

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import android.util.Rational
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.StringRes
import androidx.camera.compose.CameraXViewfinder
import androidx.camera.core.CameraSelector
import androidx.camera.core.CameraState
import androidx.camera.core.InitializationException
import androidx.camera.core.Preview
import androidx.camera.core.SurfaceRequest
import androidx.camera.core.UseCase
import androidx.camera.core.UseCaseGroup
import androidx.camera.core.ViewPort
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.lifecycle.awaitInstance
import androidx.camera.viewfinder.core.ImplementationMode
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.IntSize
import androidx.lifecycle.Observer
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import de.hugin.app.R
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import kotlinx.coroutines.awaitCancellation

/**
 * The picture of the back camera under a [frame], which runs while this and the app are shown.
 * [useCase] gets no more than it shows. In its place [broken] says that there is none.
 */
@Composable
fun CameraPicture(
    useCase: UseCase,
    @StringRes broken: Int,
    modifier: Modifier = Modifier,
    onOpen: (Boolean) -> Unit = {},
    frame: @Composable () -> Unit = {},
) {
    val context = LocalContext.current
    val view = LocalView.current
    val lifecycle = LocalLifecycleOwner.current
    val opened by rememberUpdatedState(onOpen)
    var surface by remember { mutableStateOf<SurfaceRequest?>(null) }
    var shown by remember { mutableStateOf(IntSize.Zero) }
    var isBroken by remember { mutableStateOf(false) }

    LaunchedEffect(lifecycle, useCase, shown) {
        if (shown == IntSize.Zero) return@LaunchedEffect
        val preview = Preview.Builder().build()
        preview.setSurfaceProvider { surface = it }
        val visible =
            ViewPort.Builder(Rational(shown.width, shown.height), view.display.rotation).build()
        val useCases =
            UseCaseGroup.Builder()
                .addUseCase(preview)
                .addUseCase(useCase)
                .setViewPort(visible)
                .build()
        var provider: ProcessCameraProvider? = null
        val observer =
            Observer<CameraState> {
                isBroken = it.error != null
                opened(it.type == CameraState.Type.OPEN)
            }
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
            provider?.unbind(preview, useCase)
        }
    }

    if (isBroken) {
        HuginCard {
            Text(
                stringResource(broken),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyLarge,
            )
        }
        return
    }
    Surface(
        modifier.onSizeChanged { shown = it },
        shape = MaterialTheme.shapes.medium,
        color = Palette.text,
        shadowElevation = Space.lift,
    ) {
        Box(contentAlignment = Alignment.Center) {
            surface?.let {
                // The other mode draws over the round corners.
                CameraXViewfinder(it, Modifier.fillMaxSize(), ImplementationMode.EMBEDDED)
            }
            frame()
        }
    }
}

/** Offers to allow the camera, or to go on without it as [text] says. */
@Composable
fun NoCameraPermission(@StringRes text: Int, permission: CameraPermission) {
    HuginCard {
        Text(
            stringResource(text),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyLarge,
        )
        TextButton(permission.ask, contentPadding = PaddingValues()) {
            Text(stringResource(R.string.barcode_allow_camera))
        }
    }
}

class CameraPermission(val isGranted: Boolean, val ask: () -> Unit)

/**
 * Asks when the screen opens, unless it was refused before. From then on [CameraPermission.ask]
 * does, or opens the settings of the app where Android no longer asks.
 */
@Composable
fun rememberCameraPermission(): CameraPermission {
    val activity = LocalActivity.current ?: return CameraPermission(false) {}
    val permission = Manifest.permission.CAMERA
    fun isGranted() = activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
    fun wasRefused() = activity.shouldShowRequestPermissionRationale(permission)

    var isGranted by remember { mutableStateOf(isGranted()) }
    var isAsked by rememberSaveable { mutableStateOf(false) }
    // Whether Android showed nothing if it refuses now.
    var isByButton by rememberSaveable { mutableStateOf(false) }
    LifecycleResumeEffect(activity) {
        isGranted = isGranted()
        onPauseOrDispose {}
    }
    val launcher =
        rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
            isGranted = it
            if (!it && isByButton && !wasRefused()) {
                val app = Uri.fromParts("package", activity.packageName, null)
                activity.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app))
            }
        }
    LaunchedEffect(launcher) {
        if (!isGranted && !isAsked && !wasRefused()) launcher.launch(permission)
        isAsked = true
    }
    return CameraPermission(isGranted) {
        // A second refusal is for good, but no reason to open the settings at once.
        isByButton = !wasRefused()
        launcher.launch(permission)
    }
}
