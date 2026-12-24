package de.hugin.app.ui.settings

import android.content.ActivityNotFoundException
import android.content.Context
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.LifecycleResumeEffect
import de.hugin.app.Garmin
import de.hugin.app.R

private const val GARMIN_CONNECT = "com.garmin.android.apps.connectmobile"

private fun Context.garminConnect() = packageManager.getLaunchIntentForPackage(GARMIN_CONNECT)

/**
 * Opens the Garmin Connect app, which gets the data from the watch; coming back syncs. Null when it
 * is not installed.
 */
@Composable
fun garminConnectOpener(garmin: Garmin): (() -> Unit)? {
    val context = LocalContext.current
    var app by remember { mutableStateOf(context.garminConnect()) }
    LifecycleResumeEffect(context) {
        app = context.garminConnect()
        onPauseOrDispose {}
    }
    return app?.let {
        {
            try {
                context.startActivity(it)
                garmin.onConnectOpened()
            } catch (_: ActivityNotFoundException) {
                app = null
            }
        }
    }
}

@Composable
fun GarminConnectButton(onOpen: () -> Unit) {
    TextButton(onOpen, contentPadding = PaddingValues()) {
        Text(stringResource(R.string.garmin_connect_open))
    }
}
