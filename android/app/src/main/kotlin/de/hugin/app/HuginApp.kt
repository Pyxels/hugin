package de.hugin.app

import android.app.Application
import androidx.camera.camera2.Camera2Config
import androidx.camera.core.CameraSelector
import androidx.camera.core.CameraXConfig
import de.hugin.bridge.Hugin

class HuginApp : Application(), CameraXConfig.Provider {
    private val version
        get() = packageManager.getPackageInfo(packageName, 0).versionName.orEmpty()

    val steps = Steps()
    val feedback by lazy {
        Feedback(filesDir, getSharedPreferences("feedback", MODE_PRIVATE), steps, version)
    }
    val core by lazy {
        Core(steps) { Hugin.open(filesDir.resolve("hugin.db").path, currentDay(), oldSettings()) }
    }
    val foodLogger by lazy { FoodLogger(core.about(Subject.Food)) }
    val productFinder by lazy {
        ProductFinder(core.about(Subject.Product), version)
    }
    val backup by lazy { Backup(core.about(Subject.Data), contentResolver) }
    val planImport by lazy { PlanImport(core.about(Subject.Plan), contentResolver) }
    val habitTimer by lazy { HabitTimer(this, core.about(Subject.Habit)) }
    val checkInReminders by lazy { CheckInReminders(this, core.about(Subject.CheckIn)) }
    val garmin by lazy { Garmin(this, core.about(Subject.Garmin)) }
    val claude by lazy { Claude(this, core.about(Subject.Claude)) }
    val labelReader by lazy { LabelReader(claude) }
    val mealReader by lazy { MealReader(claude, core.about(Subject.Food)) }
    val coach by lazy { Coach(claude, core.about(Subject.Coach)) }

    /** Only the back camera: to look for others makes the first start slow. */
    override fun getCameraXConfig(): CameraXConfig =
        CameraXConfig.Builder.fromConfig(Camera2Config.defaultConfig())
            .setAvailableCamerasLimiter(CameraSelector.DEFAULT_BACK_CAMERA)
            .build()
}
