package de.hugin.app.ui

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember

/** Asks for the permission for notifications where Android has one, unless it was refused. */
@Composable
fun rememberPermissionRequest(onResult: () -> Unit): () -> Unit {
    val activity = LocalActivity.current
    val launcher =
        rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
            onResult()
        }
    return remember(activity, launcher) {
        {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && activity != null) {
                val permission = Manifest.permission.POST_NOTIFICATIONS
                val isMissing =
                    activity.checkSelfPermission(permission) != PackageManager.PERMISSION_GRANTED
                if (isMissing && !activity.shouldShowRequestPermissionRationale(permission)) {
                    launcher.launch(permission)
                }
            }
        }
    }
}
