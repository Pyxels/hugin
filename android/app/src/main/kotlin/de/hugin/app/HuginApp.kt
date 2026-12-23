package de.hugin.app

import android.app.Application
import de.hugin.bridge.Hugin

class HuginApp : Application() {
    val core by lazy { Core { Hugin.open(filesDir.resolve("hugin.db").path) } }
}
