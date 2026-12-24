# Hugin

Personal dashboard for one Android phone: Garmin health data, calorie tracking, habits, check-ins. Rust core, Compose UI.

## Develop

Needs nix (flakes) and direnv. `direnv allow`, then `just` lists the recipes: `just check` is the gate, `just run` puts the debug build on the emulator `just emulator` starts, `just phone` on a phone connected over adb.

With Claude Code: `/spec <idea>` writes a spec, `/implement docs/specs/<file>` builds it. The rules are in `CLAUDE.md`.

## Cloud sessions

Paste `nix/cloud-setup.sh` into the setup script of the Claude Code cloud environment and allow `dl.google.com` (the Android SDK) next to the package manager defaults.

## Licence

Hugin is free software under the GNU General Public License, version 3 or (at your option) any later version; see [LICENSE](LICENSE).

The bundled Manrope font is under the SIL Open Font License 1.1.

The bundled food data is from the Bundeslebensmittelschlüssel 4.0 of the Max Rubner-Institut, under CC BY 4.0; see [crates/nutrition/data](crates/nutrition/data/README.md).
