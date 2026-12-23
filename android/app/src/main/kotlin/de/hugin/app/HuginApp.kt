package de.hugin.app

import android.app.Application
import de.hugin.bridge.Hugin
import java.time.LocalDate

class HuginApp : Application() {
    val core by lazy { Core { Hugin.open(filesDir.resolve("hugin.db").path, LocalDate.now()) } }
    val foodLogger by lazy { FoodLogger(core) }
    val backup by lazy { Backup(core, contentResolver) }
    val habitTimer by lazy { HabitTimer(this, core) }
    val garmin by lazy { Garmin(this, core) }
}
