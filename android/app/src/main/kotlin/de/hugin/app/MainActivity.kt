package de.hugin.app

import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.ui.theme.HuginTheme
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.ModuleStatus

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // The app is light only, so the system bars always get dark icons.
        val bars = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        val core = (application as HuginApp).core
        setContent { HuginTheme { StatusScreen(core) } }
    }
}

/** The walking skeleton's one screen: what the Rust core reports. The first feature replaces it. */
@Composable
private fun StatusScreen(core: Core) {
    val status by
        produceState<Result<List<ModuleStatus>>?>(null) {
            value = runCatching { core.read { it.status() } }
        }
    Scaffold { padding ->
        Column(Modifier.padding(padding).padding(Space.screen)) {
            Text(stringResource(R.string.status_title), style = MaterialTheme.typography.titleLarge)
            status
                ?.onSuccess { modules ->
                    modules.forEach {
                        Text(stringResource(R.string.status_module, it.name, it.schemaStep.toInt()))
                    }
                }
                ?.onFailure { Text(stringResource(R.string.status_failed, it.message.orEmpty())) }
        }
    }
}
