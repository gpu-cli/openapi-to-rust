{
  description = "Generate typed Rust models, HTTP/SSE clients, and Axum servers from OpenAPI";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      manifest = (nixpkgs.lib.importTOML ./Cargo.toml).package;
    in
    {
      packages = forAllSystems (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = manifest.name;
          inherit (manifest) version;
          src = self;
          # Reads the hashes in Cargo.lock, so there is no vendor hash to update.
          cargoLock.lockFile = ./Cargo.lock;
          cargoBuildFlags = [ "--package=openapi-to-rust" ];
          # nixpkgs' cargo hook asks aws-lc-sys to link the system library.
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.aws-lc ];
          # The test suite needs a Git submodule and network access.
          doCheck = false;
          meta = {
            inherit (manifest) description homepage;
            license = pkgs.lib.licenses.mit;
            mainProgram = "openapi-to-rust";
          };
        };
      });

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];
          packages = [
            pkgs.cargo-insta
            pkgs.cargo-nextest
            pkgs.clippy
            pkgs.rustfmt
          ];
        };
      });
    };
}
