plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

// SDK, NDK and ABI versions come from the nix dev shell (nix/android.nix).
fun env(name: String): String =
    providers.environmentVariable(name).orNull
        ?: error("$name is not set: run Gradle inside the nix dev shell")

// One version for the app: version.txt at the repository root, which release-please bumps.
val appVersion = rootDir.parentFile.resolve("version.txt").readText().trim()
val appVersionCode =
    appVersion.split('.').map(String::toInt).let { (major, minor, patch) ->
        // At least 1: the unreleased 0.0.0 still needs a valid version code.
        (major * 10_000 + minor * 100 + patch).coerceAtLeast(1)
    }

// Release key: four Gradle properties kept outside the repository, in ~/.gradle/gradle.properties.
// With none set, the release build signs with the debug key; with only some set, it fails.
val releaseKey =
    listOf("hugin.keystore", "hugin.keystore.password", "hugin.key.alias", "hugin.key.password")
        .map { providers.gradleProperty(it).orNull.orEmpty() }
val releaseKeySet = releaseKey.all(String::isNotEmpty)

check(releaseKeySet || releaseKey.none(String::isNotEmpty)) {
    "Release key: set all four hugin.* properties or none"
}

val appMinSdk = 28

// The phone gets every build, the emulator (`just emulator`) debug builds only.
val releaseAbis = listOf(env("HUGIN_ABI"))
val debugAbis = releaseAbis + env("HUGIN_EMULATOR_ABI")

val (sdkMajor, sdkMinor) = env("HUGIN_COMPILE_SDK").split('.').map(String::toInt)

android {
    namespace = "de.hugin.app"
    compileSdk { version = release(sdkMajor) { minorApiLevel = sdkMinor } }
    buildToolsVersion = env("HUGIN_BUILD_TOOLS")
    ndkVersion = env("HUGIN_NDK_VERSION")

    defaultConfig {
        applicationId = "de.hugin.app"
        minSdk = appMinSdk
        targetSdk = sdkMajor
        versionCode = appVersionCode
        versionName = appVersion
    }

    signingConfigs {
        if (releaseKeySet) {
            create("release") {
                storeFile = file(releaseKey[0])
                storePassword = releaseKey[1]
                keyAlias = releaseKey[2]
                keyPassword = releaseKey[3]
            }
        }
    }

    buildTypes {
        // Installs next to the released app, so a development build never touches real data.
        debug {
            applicationIdSuffix = ".debug"
            ndk { abiFilters += debugAbis }
        }
        release {
            ndk { abiFilters += releaseAbis }
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            signingConfig = signingConfigs.getByName(if (releaseKeySet) "release" else "debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    lint {
        warningsAsErrors = true
        // Version nags (dependencies are updated on purpose, not by a failing build), ChromeOS
        // (the build is arm64 for one phone), extraction rules (it asks for those of Android 11
        // too, where allowBackup="false" is enough), the app's own locale (the release is an APK,
        // not a bundle split by language), and en dashes (the project uses none).
        disable +=
            listOf(
                "AppBundleLocaleChanges",
                "ChromeOsAbiSupport",
                "DataExtractionRules",
                "GradleDependency",
                "NewerVersionAvailable",
                "AndroidGradlePluginVersion",
                "OldTargetApi",
                "TypographyDashes",
            )
    }
}

kotlin { compilerOptions { allWarningsAsErrors = true } }

/**
 * Runs android/build-rust.sh, which writes into [outputDir]. Always runs: cargo knows what changed.
 */
abstract class RustBuild : Exec() {
    @get:Input abstract val arguments: ListProperty<String>

    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    init {
        outputs.upToDateWhen { false }
        executable = "./build-rust.sh"
        argumentProviders.add(
            CommandLineArgumentProvider {
                val dir = outputDir.get().asFile.absolutePath
                arguments.get().map { if (it == "<dir>") dir else it }
            }
        )
    }
}

androidComponents {
    onVariants { variant ->
        val release = variant.buildType == "release"
        val bindings =
            tasks.register<RustBuild>("${variant.name}RustBindings") {
                workingDir = rootDir
                arguments.set(listOf("bindings", "<dir>"))
                // Fresh each time, so a type the core no longer exports does not linger.
                doFirst { outputDir.get().asFile.deleteRecursively() }
            }
        variant.sources.kotlin?.addGeneratedSourceDirectory(bindings, RustBuild::outputDir)
        val library =
            tasks.register<RustBuild>("${variant.name}RustLibrary") {
                workingDir = rootDir
                arguments.set(
                    listOf("library", if (release) "release" else "dev", "<dir>", "$appMinSdk") +
                        if (release) releaseAbis else debugAbis
                )
                doFirst { outputDir.get().asFile.deleteRecursively() }
            }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(library, RustBuild::outputDir)
    }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.material3)
    implementation(libs.compose.ui)
    implementation(libs.activity.compose)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.lifecycle.viewmodel.compose)
    implementation(libs.coroutines.android)
    implementation(libs.camera.camera2)
    implementation(libs.camera.lifecycle)
    implementation(libs.camera.compose)
    implementation(libs.zxing.cpp)
    implementation(variantOf(libs.jna) { artifactType("aar") })
}
