{ config, pkgs, ... }:

let
  riceDir = /h/rustos/userspace/desktop-rice;
in
{
  # ─── Home Manager Options ────────────────────────────────────────────────
  home.stateVersion = "24.05";
  home.username = "user";
  home.homeDirectory = "/home/user";

  # ─── Programs ─────────────────────────────────────────────────────────────
  programs.niri = {
    enable = true;
    settings = builtins.readFile "${riceDir}/.config/niri/config.kdl";
  };

  programs.waybar = {
    enable = true;
    configFile = "${riceDir}/.config/waybar/config.jsonc";
    styleFile = "${riceDir}/.config/waybar/style.css";
  };

  programs.foot = {
    enable = true;
    settings = builtins.readFile "${riceDir}/.config/foot/foot.ini";
  };

  programs.alacritty = {
    enable = true;
    settings = builtins.fromTOML (builtins.readFile "${riceDir}/.config/alacritty/alacritty.toml");
  };

  programs.kitty = {
    enable = true;
    configFile = "${riceDir}/.config/kitty/kitty.conf";
  };

  programs.fuzzel = {
    enable = true;
    configFile = "${riceDir}/.config/fuzzel/fuzzel.ini";
  };

  programs.wofi = {
    enable = true;
    configFile = "${riceDir}/.config/wofi/config";
    styleFile = "${riceDir}/.config/wofi/style.css";
  };

  programs.rofi = {
    enable = true;
    configFile = "${riceDir}/.config/rofi/launcher.rasi";
  };

  programs.mako = {
    enable = true;
    configFile = "${riceDir}/.config/mako/config";
  };

  programs.swaync = {
    enable = true;
    configFile = "${riceDir}/.config/swaync/config.json";
  };

  programs.swaylock = {
    enable = true;
    configFile = "${riceDir}/.config/swaylock/config";
    extraOptions = ''
      image=${riceDir}/wallpapers/yamiwall_lock.png
    '';
  };

  # ─── Window Manager (niri) ────────────────────────────────────────────────
  wayland.windowManager.niri = {
    enable = true;
    # Niri config is handled by programs.niri above
  };

  # ─── Fonts ────────────────────────────────────────────────────────────────
  fonts.fonts = with pkgs; [
    jetbrains-mono-nerd-font
    noto-fonts-emoji
    noto-fonts-cjk
  ];

  fonts.fontconfig = {
    enable = true;
    userFonts = with pkgs; [
      jetbrains-mono-nerd-font
      noto-fonts-emoji
    ];
  };

  # ─── Packages ─────────────────────────────────────────────────────────────
  home.packages = with pkgs; [
    # Core Wayland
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
    pipewire
    wireplumber
    pavucontrol
    playerctl
    polkit-gnome
    swayidle
    imagemagick

    # Utilities
    jq
    yq
    btop
    htop
    fd
    ripgrep
    eza
    bat
    zoxide
    starship

    # Development
    git
    neovim
    helix
    cargo
    rustc
    python3
    python3Packages.numpy
    python3Packages.pillow
    python3Packages.pygobject3

    # Themes & Icons
    papirus-icon-theme
    catppuccin-gtk-theme
  ];

  # ─── Systemd User Services ────────────────────────────────────────────────
  systemd.user.services = {
    # Waybar
    waybar = {
      description = "Waybar status bar";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${pkgs.waybar}/bin/waybar";
        Restart = "on-failure";
        RestartSec = 5;
      };
    };

    # Mako notifications
    mako = {
      description = "Mako notification daemon";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${pkgs.mako}/bin/mako";
        Restart = "on-failure";
        Environment = "WAYLAND_DISPLAY=${config.wayland.display}";
      };
    };

    # Swaync (alternative notification center)
    swaync = {
      description = "Swaync notification center";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${pkgs.swaync}/bin/swaync";
        Restart = "on-failure";
      };
    };

    # Swayidle
    swayidle = {
      description = "Sway idle manager";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${pkgs.swayidle}/bin/swayidle -w timeout 300 'swaylock -f -c 07060c --image ${riceDir}/wallpapers/yamiwall_lock.png --scaling fill --clock --indicator --indicator-radius 100 --indicator-thickness 7 --ring-color d9577c --key-hl-color d9577c --line-color 00000000 --inside-color 07060c88 --text-color ece6ff --grace 2 --fade-in 0.3' timeout 600 'wlopm --off *' resume 'wlopm --on *' before-sleep 'swaylock -f -c 07060c --image ${riceDir}/wallpapers/yamiwall_lock.png --scaling fill --clock --indicator --indicator-radius 100 --indicator-thickness 7 --ring-color d9577c --key-hl-color d9577c --line-color 00000000 --inside-color 07060c88 --text-color ece6ff --grace 2 --fade-in 0.3'";
        Restart = "on-failure";
      };
    };

    # Polkit agent
    polkit = {
      description = "Polkit authentication agent";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${pkgs.polkit-gnome}/libexec/polkit-gnome-authentication-agent-1";
        Restart = "on-failure";
      };
    };

    # yamiwall animated wallpaper
    yamiwall = {
      description = "yamiwall animated wallpaper (espectro scene)";
      wantedBy = [ "graphical-session.target" ];
      serviceConfig = {
        ExecStart = "${riceDir}/.local/bin/yamiwall-wayland";
        Restart = "on-failure";
        RestartSec = 5;
        Environment = "WAYLAND_DISPLAY=${config.wayland.display}";
      };
    };
  };

  # ─── XDG Configuration ────────────────────────────────────────────────────
  xdg.configFile = {
    # Starship prompt
    "starship.toml".text = ''
      format = """
      $username\
      $hostname\
      $directory\
      $git_branch\
      $git_status\
      $cmd_duration\
      $line_break\
      $character"""

      [username]
      show_always = true
      format = "[$user]($style) "
      style_user = "bold #d9577c"
      style_root = "bold #f38ba8"

      [hostname]
      ssh_only = false
      format = "@[$hostname]($style) "
      style = "bold #56304f"

      [directory]
      truncation_length = 3
      truncation_symbol = "…/"
      style = "bold #ece6ff"

      [git_branch]
      symbol = " "
      format = "on [$symbol$branch]($style) "
      style = "bold #89b4fa"

      [git_status]
      format = "([$all_status$ahead_behind]($style) )"
      style = "bold #f9e2af"
      conflicted = "⚔"
      ahead = "⇡"
      behind = "⇣"
      diverged = "⇕"
      untracked = "?"
      stashed = "$"
      modified = "!"
      staged = "+"
      renamed = "→"
      deleted = "✘"

      [cmd_duration]
      min_time = 2000
      format = "took [$duration]($style) "
      style = "bold #a6e3a1"

      [character]
      success_symbol = "[❯](bold #d9577c)"
      error_symbol = "[❯](bold #f38ba8)"
      vicmd_symbol = "[❮](bold #f9e2af)"
    '';

    # GTK theme
    "gtk-3.0/settings.ini".text = '
      [Settings]
      gtk-theme-name = Catppuccin-Mocha-Standard-Mauve-Dark
      gtk-icon-theme-name = Papirus-Dark
      gtk-font-name = JetBrains Mono 11
      gtk-cursor-theme-name = Bibata-Modern-Ice
      gtk-cursor-theme-size = 24
      gtk-application-prefer-dark-theme = true
      gtk-enable-animations = true
    ';

    "gtk-4.0/settings.ini".text = '
      [Settings]
      gtk-theme-name = Catppuccin-Mocha-Standard-Mauve-Dark
      gtk-icon-theme-name = Papirus-Dark
      gtk-font-name = JetBrains Mono 11
      gtk-cursor-theme-name = Bibata-Modern-Ice
      gtk-cursor-theme-size = 24
    ';
  };

  # ─── Environment Variables ────────────────────────────────────────────────
  home.sessionVariables = {
    # Wayland
    MOZ_ENABLE_WAYLAND = "1";
    QT_QPA_PLATFORM = "wayland";
    QT_QPA_PLATFORMTHEME = "qt6ct";
    SDL_VIDEODRIVER = "wayland";
    _JAVA_AWT_WM_NONREPARENTING = "1";

    # GTK
    GTK_THEME = "Catppuccin-Mocha-Standard-Mauve-Dark";
    ICON_THEME = "Papirus-Dark";

    # Cursor
    XCURSOR_THEME = "Bibata-Modern-Ice";
    XCURSOR_SIZE = "24";

    # Editor
    EDITOR = "nvim";
    VISUAL = "nvim";

    # Path
    PATH = "${config.home.homeDirectory}/.local/bin:${config.home.homeDirectory}/.cargo/bin";
  };

  # ─── Shell (using starship) ───────────────────────────────────────────────
  programs.zsh = {
    enable = true;
    enableCompletion = true;
    enableAutosuggestions = true;
    enableSyntaxHighlighting = true;
    historyIgnoreSpace = true;
    shellAliases = {
      ls = "eza --icons";
      ll = "eza -la --icons";
      cat = "bat";
      grep = "rg";
      find = "fd";
      top = "btop";
      vim = "nvim";
      vi = "nvim";
    };
    initExtra = ''
      eval "$(starship init zsh)"
      eval "$(zoxide init zsh)"
    '';
  };

  programs.bash = {
    enable = true;
    initExtra = ''
      eval "$(starship init bash)"
      eval "$(zoxide init bash)"
    '';
    shellAliases = {
      ls = "eza --icons";
      ll = "eza -la --icons";
      cat = "bat";
      grep = "rg";
      find = "fd";
      top = "btop";
      vim = "nvim";
      vi = "nvim";
    };
  };

  # ─── Wallpapers ───────────────────────────────────────────────────────────
  home.file."wallpapers/yamiwall_lock.png".source = "${riceDir}/scripts/generate-lock-wallpaper.sh";

  # ─── Scripts ──────────────────────────────────────────────────────────────
  home.file.".local/bin/yamiwall-wayland".source = "${riceDir}/.local/bin/yamiwall-wayland";
  home.file.".local/bin/swaylock-yami".source = "${riceDir}/.local/bin/swaylock-yami";
  home.file.".local/bin/waybar-audio-visualizer".source = "${riceDir}/.local/bin/waybar-audio-visualizer";
  home.file.".local/bin/check-updates".source = "${riceDir}/.local/bin/check-updates";

  # ─── Niri Window Rules (additional) ────────────────────────────────────────
  # These are appended to the niri config
  programs.niri.extraConfig = ''
    # Glass/blur rules for specific windows
    window-rule "fuzzel" {
      blur true
      blur-radius 30
      border-radius 16
      opacity 0.95
    }

    window-rule "wofi" {
      blur true
      blur-radius 30
      border-radius 20
      opacity 0.95
    }

    window-rule "mako" {
      blur true
      blur-radius 30
      border-radius 14
      opacity 0.95
    }

    window-rule "swaync" {
      blur true
      blur-radius 30
      border-radius 16
      opacity 0.95
    }

    window-rule "yamiwall-wayland" {
      layer "background"
      blur false
      opacity 1.0
    }

    window-rule "pavucontrol" {
      floating true
      border-radius 12
      blur true
      blur-radius 20
      opacity 0.95
    }
  '';
}