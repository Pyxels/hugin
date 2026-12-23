# The Android emulator with one system image, for `just emulator`. A package of its own, not part
# of the dev shell, so CI and cloud sessions never download it.
{pkgs}:
(pkgs.androidenv.composeAndroidPackages {
  platformVersions = ["36"];
  includeEmulator = true;
  includeSystemImages = true;
  systemImageTypes = ["default"];
  abiVersions = ["x86_64"];
  includeCmake = false;
}).androidsdk
