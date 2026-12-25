{
  pkgs,
  rust,
  android,
  git-hooks,
}:
pkgs.mkShell {
  inherit (git-hooks) shellHook;
  packages =
    git-hooks.enabledPackages
    ++ android.packages
    ++ (with pkgs; [
      rust
      cargo-ndk # cross-compiles the Rust library for Android
      jdk21
      gradle_9
      just
      jq # the crate boundary check in `just check`
      gh
      sqlite # `just try-seed`
      unzip # `just fetch-reports`
    ]);
  ANDROID_HOME = android.sdk;
  ANDROID_SDK_ROOT = android.sdk;
  ANDROID_NDK_HOME = android.ndk;
  HUGIN_COMPILE_SDK = android.platformVersion;
  HUGIN_BUILD_TOOLS = android.buildToolsVersion;
  HUGIN_NDK_VERSION = android.ndkVersion;
  HUGIN_ABI = android.abi;
  # A plain adb or gradle never reaches a connected phone
  ANDROID_SERIAL = "emulator-5554";
  HUGIN_EMULATOR_ABI = android.emulatorAbi;
  JAVA_HOME = pkgs.jdk21.home;
  GRADLE_OPTS = "-Dorg.gradle.project.android.aapt2FromMavenOverride=${android.aapt2}";
}
