{ config, pkgs, ... }:

{
  # ─── NixOS System Configuration ──────────────────────────────────────────
  imports = [ ./hardware-configuration.nix ];

  # Boot loader
  boot.loader.systemd-boot.enable = true;
  boot.loader.efi.canTouchEfiVariables = true;

  # Networking
  networking.hostName = "yamiwall-rice";
  networking.networkmanager.enable = true;

  # ─── Graphics & Wayland ──────────────────────────────────────────────────
  hardware.opengl.enable = true;
  hardware.vulkan = {
    enable = true;
    layers = [ pkgs.VulkanTools pkgs.vulkan-tools ];
  };

  # Enable PipeWire
  pipewire = {
    enable = true;
    alsa.enable = true;
    alsa.support32Bit = true;
    pulse.enable = true;
    jack.enable = true;
  };

  wireplumber.enable = true;

  # ─── Input ────────────────────────────────────────────────────────────────
  services.libinput = {
    enable = true;
    touchpad = {
      naturalScroll = true;
      tapToClick = true;
      dragLock = true;
    };
  };

  # ─── Fonts ────────────────────────────────────────────────────────────────
  fonts = {
    enableDefaultPackages = true;
    enableFontDir = true;
    packages = with pkgs; [
      jetbrains-mono-nerd-font
      noto-fonts-emoji
      noto-fonts-cjk
      papirus-icon-theme
    ];
    fontconfig = {
      enable = true;
      defaultFonts = {
        monospace = "JetBrains Mono Nerd Font";
        sansSerif = "Noto Sans";
        serif = "Noto Serif";
      };
    };
  };

  # ─── Display Manager ──────────────────────────────────────────────────────
  services.displayManager = {
    lightdm = {
      enable = true;
      greeter.session = "niri";
    };
  };

  # ─── Desktop Environment ──────────────────────────────────────────────────
  services.xserver = {
    enable = true;
    displayManager.defaultSession = "niri";
    windowManager.niri = {
      enable = true;
    };
    desktopManager = {
      gnome.enable = false;
      plasma5.enable = false;
    };
  };

  # ─── Wayland ──────────────────────────────────────────────────────────────
  hardware.enableRedistributableFirmware = true;
  services.udev.packages = [ pkgs.hwdata ];

  # ─── Users ────────────────────────────────────────────────────────────────
  users.users.user = {
    isNormalUser = true;
    description = "User";
    extraGroups = [ "networkmanager" "wheel" "video" "audio" "input" "seat" ];
    packages = with pkgs; [
      niri
      waybar
      foot
      alacritty
      kitty
      fuzzel
      wofi
      rofi
      mako
      swaync
      swaylock-effects
      grim
      slurp
      wl-clipboard
      brightnessctl
      pavucontrol
      playerctl
      swayidle
      imagemagick
      jetbrains-mono-nerd-font
      noto-fonts-emoji
      papirus-icon-theme
      starship
      zoxide
      eza
      bat
      fd
      ripgrep
      btop
      neovim
      helix
      git
      cargo
      rustc
      python3
      python3Packages.numpy
      python3Packages.pillow
      python3Packages.pygobject3
    ];
    shell = pkgs.zsh;
  };

  # ─── Systemd Services ─────────────────────────────────────────────────────
  systemd.user.services = {
    waybar = {
      description = "Waybar status bar";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${pkgs.waybar}/bin/waybar";
        Restart = "on-failure";
        RestartSec = 5;
      };
    };

    mako = {
      description = "Mako notification daemon";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${pkgs.mako}/bin/mako";
        Restart = "on-failure";
      };
    };

    swaync = {
      description = "Swaync notification center";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${pkgs.swaync}/bin/swaync";
        Restart = "on-failure";
      };
    };

    swayidle = {
      description = "Sway idle manager";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${pkgs.swayidle}/bin/swayidle -w timeout 300 'swaylock -f -c 07060c --image /home/user/Pictures/wallpapers/yamiwall_lock.png --scaling fill --clock --indicator --indicator-radius 100 --indicator-thickness 7 --ring-color d9577c --key-hl-color d9577c --line-color 00000000 --inside-color 07060c88 --text-color ece6ff --grace 2 --fade-in 0.3' timeout 600 'wlopm --off *' resume 'wlopm --on *' before-sleep 'swaylock -f -c 07060c --image /home/user/Pictures/wallpapers/yamiwall_lock.png --scaling fill --clock --indicator --indicator-radius 100 --indicator-thickness 7 --ring-color d9577c --key-hl-color d9577c --line-color 00000000 --inside-color 07060c88 --text-color ece6ff --grace 2 --fade-in 0.3'";
        Restart = "on-failure";
      };
    };

    polkit = {
      description = "Polkit authentication agent";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${pkgs.polkit-gnome}/libexec/polkit-gnome-authentication-agent-1";
        Restart = "on-failure";
      };
    };

    yamiwall = {
      description = "yamiwall animated wallpaper";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "/home/user/.local/bin/yamiwall-wayland";
        Restart = "on-failure";
        RestartSec = 5;
      };
    };
  };

  # ─── Environment ──────────────────────────────────────────────────────────
  environment.variables = {
    MOZ_ENABLE_WAYLAND = "1";
    QT_QPA_PLATFORM = "wayland";
    QT_QPA_PLATFORMTHEME = "qt6ct";
    SDL_VIDEODRIVER = "wayland";
    _JAVA_AWT_WM_NONREPARENTING = "1";
    XCURSOR_THEME = "Bibata-Modern-Ice";
    XCURSOR_SIZE = "24";
    GTK_THEME = "Catppuccin-Mocha-Standard-Mauve-Dark";
    ICON_THEME = "Papirus-Dark";
  };

  # ─── Hardware ─────────────────────────────────────────────────────────────
  # Hardware config is imported from hardware-configuration.nix
  # Generate with: nixos-generate-config --show-hardware-config > hardware-configuration.nix

  # ─── Nix Settings ─────────────────────────────────────────────────────────
  nix.settings.experimental-features = [ "nix-command" "flakes" ];

  # ─── Allow Unfree ─────────────────────────────────────────────────────────
  nixpkgs.config.allowUnfree = true;
}