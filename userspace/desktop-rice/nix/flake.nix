{
  description = "yamiwall rice configuration - niri Wayland desktop with glass effects";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    home-manager = {
      url = "github:nix-community/home-manager/release-24.05";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    niri = {
      url = "github:yaahc/niri";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, home-manager, niri, ... }@inputs: let
    system = "x86_64-linux";
    pkgs = nixpkgs.legacyPackages.${system};
  in {
    homeConfigurations = {
      "user" = home-manager.lib.homeManagerConfiguration {
        pkgs = pkgs;
        extraSpecialArgs = { inherit pkgs; };
        modules = [
          ({ config, pkgs, ... }: {
            imports = [
              ./homemanager.nix
            ];
          })
        ];
      };
    };

    # NixOS module (if using NixOS)
    nixosConfigurations = {
      "desktop" = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [
          ({ config, pkgs, ... }: {
            imports = [
              niri.nixosModules.niri
              ./nixos.nix
            ];
          })
        ];
      };
    };

    # Development shell
    devShells.${system}.default = pkgs.mkShell {
      buildInputs = with pkgs; [
        # Rust toolchain
        rustc
        cargo
        # Build dependencies
        pkg-config
        wayland-protocols
        libwayland
        libxkbcommon
        pipewire
        gst_all1.gstreamer
        gst_all1.gst-plugins-base
        gst_all1.gst-plugins-good
        gst_all1.gst-plugins-bad
        # Python
        python3
        python3Packages.numpy
        python3Packages.pillow
        python3Packages.pygobject3
        # Tools
        imagemagick
        grim
        slurp
        wl-clipboard
      ];
      SHELL_HOOK = ''
        echo "yamiwall rice development shell"
        echo "Run 'cargo build --release' in yamiwall_port/"
        echo "Run 'python3 yamiwall_wayland.py' for Python version"
      '';
    };

    # Package the rice as a Nix package
    packages.${system}.yamiwall-rice = pkgs.runCommand "yamiwall-rice" {} ''
      mkdir -p $out
      cp -r ${./.}/* $out/
      # Make scripts executable
      chmod +x $out/install.sh
      chmod +x $out/.local/bin/*
    '';
  };
}