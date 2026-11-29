{
  description = "mcrs development shell";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { nixpkgs, rust-overlay, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forEachSystem =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          f (
            import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            }
          )
        );
    in
    {
      formatter = forEachSystem (pkgs: pkgs.nixfmt);

      devShells = forEachSystem (
        pkgs:
        let
          lib = pkgs.lib;
          isLinux = pkgs.stdenv.hostPlatform.isLinux;
          workspace = (lib.importTOML ./rust-toolchain.toml).toolchain;
          lints = (lib.importTOML ./lints/rust-toolchain.toml).toolchain;
          rust = pkgs.rust-bin.fromRustupToolchain {
            inherit (workspace) channel targets;
            components = lib.unique (workspace.components ++ lints.components);
          };
          version = lib.importJSON ./assets/minecraft/version.json;
          jdk = pkgs."jdk${toString version.java_version}";
          wasm-bindgen-cli = pkgs.buildWasmBindgenCli rec {
            src = pkgs.fetchCrate {
              pname = "wasm-bindgen-cli";
              version = "0.2.128";
              hash = "sha256-a7lcXJnnZkYReja+iUO7NqqrWyv3toxnUgQb8s4IS5s=";
            };
            cargoDeps = pkgs.rustPlatform.fetchCargoVendor {
              inherit src;
              inherit (src) pname version;
              hash = "sha256-R1Tas33Ursy8kqsxguAkG0ZhNed2n5uFTAhw1l2qlLY=";
            };
          };
          runtimeLibs = lib.optionals isLinux (
            with pkgs;
            [
              alsa-lib-with-plugins
              libGL
              libxkbcommon
              vulkan-loader
              wayland
              libx11
              libxcursor
              libxi
              libxrandr
            ]
          );
        in
        {
          default = pkgs.mkShell {
            packages = [
              rust
              pkgs.cargo-nextest
              wasm-bindgen-cli
              pkgs.binaryen
              jdk
              pkgs.jq
              pkgs.curl
              pkgs.perl
              pkgs.pkg-config
            ]
            ++ runtimeLibs;
            JAVA_HOME = jdk.home;
            LD_LIBRARY_PATH = lib.optionalString isLinux (lib.makeLibraryPath runtimeLibs);
          };
        }
      );
    };
}
