package de.hugin.app.ui.food

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.lifecycle.compose.LifecycleResumeEffect
import de.hugin.app.Asked
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.readCode

/** The longest barcode, with a digit for the outer pack. */
private const val MOST_DIGITS = 14

/**
 * Finds a product by its barcode, read by the camera or typed. When that fails, [onByHand] opens
 * the own-food form, with the code if it is one. The camera still reads while the screen closes, so
 * a code only counts while it [isOpen].
 */
@Composable
fun BarcodeScreen(
    finder: ProductFinder,
    isOpen: () -> Boolean,
    onBack: () -> Unit,
    onFound: (FoodLookup) -> Unit,
    onByHand: (code: String?) -> Unit,
) {
    var typed by rememberSaveable { mutableStateOf("") }
    finder.OnFound(onFound)
    val permission = rememberCameraPermission()

    Scaffold { padding ->
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .consumeWindowInsets(padding)
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            SubHeader(stringResource(R.string.barcode_scan), onBack)
            if (permission.isGranted) {
                BarcodeCamera(onRead = { if (isOpen() && finder.scan(it)) typed = it })
            } else {
                NoPermission(permission.ask)
            }
            CodeCard(
                typed,
                // An answer to another code says nothing about this one.
                finder.lookup?.takeIf { it.text == typed },
                onChange = { typed = it },
                onLookUp = { finder.lookUp(typed) },
                onByHand = { onByHand(readCode(typed)) },
            )
        }
    }
}

/** Hands over what the lookup found, once. */
@Composable
fun ProductFinder.OnFound(onFound: (FoodLookup) -> Unit) {
    val found = lookup?.answer ?: return
    LaunchedEffect(found) {
        // Back may have given it up since.
        if (lookup?.answer !== found) return@LaunchedEffect
        clear()
        onFound(found)
    }
}

@Composable
private fun NoPermission(onAsk: () -> Unit) {
    HuginCard {
        Text(
            stringResource(R.string.barcode_no_permission),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyLarge,
        )
        TextButton(onAsk, contentPadding = PaddingValues()) {
            Text(stringResource(R.string.barcode_allow_camera))
        }
    }
}

@Composable
private fun CodeCard(
    typed: String,
    asked: Asked<FoodLookup>?,
    onChange: (String) -> Unit,
    onLookUp: () -> Unit,
    onByHand: () -> Unit,
) {
    val isWaiting = asked?.isWaiting == true
    HuginCard {
        OutlinedTextField(
            typed,
            { text -> onChange(text.filter { it in '0'..'9' }.take(MOST_DIGITS)) },
            Modifier.fillMaxWidth(),
            label = { Text(stringResource(R.string.barcode_number)) },
            isError = asked?.error is BridgeException.BarcodeInvalid,
            singleLine = true,
            keyboardOptions =
                KeyboardOptions(
                    keyboardType = KeyboardType.Number,
                    imeAction = ImeAction.Search,
                ),
            keyboardActions = KeyboardActions { if (typed.isNotEmpty()) onLookUp() },
            shape = MaterialTheme.shapes.small,
        )
        if (isWaiting) {
            Text(
                stringResource(R.string.barcode_looking_up),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
            LinearProgressIndicator(Modifier.fillMaxWidth())
        }
        asked?.error?.let {
            Text(
                it.text(),
                color = MaterialTheme.colorScheme.error,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        Button(
            onLookUp,
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = typed.isNotEmpty() && !isWaiting,
        ) {
            Text(stringResource(R.string.barcode_look_up))
        }
        if (asked?.error != null) {
            TextButton(onByHand, Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)) {
                Text(stringResource(R.string.barcode_by_hand))
            }
        }
    }
}

private class CameraPermission(val isGranted: Boolean, val ask: () -> Unit)

/**
 * Asks when the screen opens, unless it was refused before. From then on [CameraPermission.ask]
 * does, or opens the settings of the app where Android no longer asks.
 */
@Composable
private fun rememberCameraPermission(): CameraPermission {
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
