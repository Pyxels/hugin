# The Android toolchain: the one place for its versions. Gradle reads them from the dev shell's
# environment (android/app/build.gradle.kts).
{pkgs}: let
  # major.minor, as the androidx libraries ask for a minor API level
  platformVersion = "37.2";
  buildToolsVersion = "37.0.0";
  ndkVersion = "29.0.14206865";
  composition = pkgs.androidenv.composeAndroidPackages {
    platformVersions = [platformVersion];
    buildToolsVersions = [buildToolsVersion];
    includeNDK = true;
    ndkVersions = [ndkVersion];
    includeCmake = false;
  };
in rec {
  inherit platformVersion buildToolsVersion ndkVersion;
  sdk = "${composition.androidsdk}/libexec/android-sdk";
  ndk = "${sdk}/ndk/${ndkVersion}";
  # Gradle would fetch its own aapt2 from Maven, which does not run on NixOS-style systems.
  aapt2 = "${sdk}/build-tools/${buildToolsVersion}/aapt2";
  packages = [composition.androidsdk];
  # The phone. An emulator would add x86_64-linux-android here and in the app's ABI list.
  rustTarget = "aarch64-linux-android";
  abi = "arm64-v8a";
}
