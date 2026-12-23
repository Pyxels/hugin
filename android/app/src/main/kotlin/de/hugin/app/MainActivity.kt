package de.hugin.app

import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import de.hugin.app.ui.App
import de.hugin.app.ui.AppLocale
import de.hugin.app.ui.theme.HuginTheme

class MainActivity : ComponentActivity() {
    /** The app is English whatever the phone's language is: numbers and dates follow the texts. */
    override fun attachBaseContext(base: Context) {
        val config = Configuration(base.resources.configuration).apply { setLocale(AppLocale) }
        super.attachBaseContext(base.createConfigurationContext(config))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // The app is light only, so the system bars always get dark icons.
        val bars = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        val app = application as HuginApp
        setContent { HuginTheme { App(app.core, app.foodLogger, app.backup, app.garmin) } }
    }
}
