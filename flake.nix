{
    inputs.nixpkgs.url = "github:nixos/nixpkgs/nixos-26.11";
    outputs = { self, nixpkgs }: let
        systems = [
            "x86_64-linux"
            "aarch64-linux"
            "x86_64-darwin"
            "aarch64-darwin"
        ];
        forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f system);
    in {
        devShells = forAllSystems (system: let
            pkgs = nixpkgs.legacyPackages.${system};
        in {
            default = pkgs.mkShell {
                packages = with pkgs; [
                    cargo
                    rustc
                    clippy
                    rust-analyzer
                ];

                RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";

                LD_LIBRARY_PATH = with pkgs; lib.makeLibraryPath [
                    wayland
                    libx11
                    libxrandr
                    libxkbcommon
                    libGL
                    vulkan-loader
                ];
            };
        });
    };
}
