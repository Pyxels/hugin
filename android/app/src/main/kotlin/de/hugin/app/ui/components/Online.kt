package de.hugin.app.ui.components

import android.net.ConnectivityManager
import android.net.Network
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LifecycleStartEffect

/** Whether the phone has a network. It says so before a request fails. */
@Composable
fun rememberIsOnline(): Boolean {
    val context = LocalContext.current
    val manager = remember(context) { context.getSystemService(ConnectivityManager::class.java) }
    var isOnline by remember { mutableStateOf(manager.activeNetwork != null) }
    LifecycleStartEffect(manager) {
        isOnline = manager.activeNetwork != null
        val callback =
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) {
                    isOnline = true
                }

                override fun onLost(network: Network) {
                    isOnline = false
                }
            }
        manager.registerDefaultNetworkCallback(callback)
        onStopOrDispose { manager.unregisterNetworkCallback(callback) }
    }
    return isOnline
}
