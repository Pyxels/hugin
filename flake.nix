{
  description = "Hugin: personal dashboard";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    git-hooks = {
      url = "github:cachix/git-hooks.nix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = {
    self,
    nixpkgs,
    rust-overlay,
    git-hooks,
    ...
  }: let
    system = "x86_64-linux";
    pkgs = import nixpkgs {
      inherit system;
      overlays = [rust-overlay.overlays.default];
      # The Android SDK is unfree and its licence has to be accepted.
      config = {
        allowUnfree = true;
        android_sdk.accept_license = true;
      };
    };
    android = import ./nix/android.nix {inherit pkgs;};
    rust = pkgs.rust-bin.stable.latest.default.override {
      extensions = ["rust-src" "rust-analyzer"];
      targets = android.rustTargets;
    };
  in {
    checks.${system}.git-hooks = import ./nix/git-hooks.nix {inherit git-hooks system pkgs rust;};

    devShells.${system}.default = import ./nix/devshell.nix {
      inherit pkgs rust android;
      git-hooks = self.checks.${system}.git-hooks;
    };

    packages.${system}.emulator = import ./nix/emulator.nix {inherit pkgs;};

    formatter.${system} = pkgs.alejandra;
  };
}
