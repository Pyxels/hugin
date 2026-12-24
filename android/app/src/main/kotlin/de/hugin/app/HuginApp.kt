package de.hugin.app

import android.app.Application
import androidx.camera.camera2.Camera2Config
import androidx.camera.core.CameraSelector
import androidx.camera.core.CameraXConfig
import de.hugin.bridge.Hugin
import java.time.LocalDate

class HuginApp : Application(), CameraXConfig.Provider {
    val core by lazy {
        Core { Hugin.open(filesDir.resolve("hugin.db").path, LocalDate.now(), oldSettings()) }
    }
    val foodLogger by lazy { FoodLogger(core) }
    val productFinder by lazy {
        ProductFinder(core, packageManager.getPackageInfo(packageName, 0).versionName.orEmpty())
    }
    val backup by lazy { Backup(core, contentResolver) }
    val planImport by lazy { PlanImport(core, contentResolver) }
    val habitTimer by lazy { HabitTimer(this, core) }
    val checkInReminders by lazy { CheckInReminders(this, core) }
    val garmin by lazy { Garmin(this, core) }
    val claude by lazy { Claude(this, core) }
    val labelReader by lazy { LabelReader(claude) }
    val mealReader by lazy { MealReader(claude, core) }
    val coach by lazy { Coach(claude, core) }

    /** Only the back camera: to look for others makes the first start slow. */
    override fun getCameraXConfig(): CameraXConfig =
        CameraXConfig.Builder.fromConfig(Camera2Config.defaultConfig())
            .setAvailableCamerasLimiter(CameraSelector.DEFAULT_BACK_CAMERA)
            .build()
}
