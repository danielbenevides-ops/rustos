# Migration Guide: From NixOS to RUSTOS

## Overview

This is the **largest paradigm shift** among all migrations. NixOS is **declarative, reproducible, and atomic**; RUSTOS is **imperative, mutable, and traditional**.

| Aspect | NixOS | RUSTOS |
|--------|-------|--------|
| Configuration | `/etc/nixos/configuration.nix` | `/etc/` files (imperative) |
| Package mgmt | `nix-env`, `nix profile`, flakes | `xbps-install`, `xbps-remove` |
| System state | Immutable (/nix/store) | Mutable (/usr, /etc, /var) |
| Rollbacks | `nixos-rebuild switch --rollback` | Manual / bootloader entries |
| Reproducibility | High (bit-for-bit) | Low (traditional) |
| Learning curve | Steep | Moderate |

---

## Package Management: Declarative → Imperative

### Conceptual Differences

```nix
# NixOS: configuration.nix (declarative)
{ config, pkgs, ... }:
{
  environment.systemPackages = with pkgs; [
    vim git firefox docker
    (python3.withPackages (ps: [ ps.requests ps.numpy ]))
  ];
  
  services.docker.enable = true;
  services.openssh.enable = true;
  
  users.users.alice = {
    isNormalUser = true;
    extraGroups = [ "wheel" "docker" ];
  };
}
```

```bash
# RUSTOS: Imperative commands (run once, system changes)
xbps-install -S vim git firefox docker
xbps-install -S python3 python3-requests python3-numpy

ln -s /etc/sv/docker /var/service/
ln -s /etc/sv/sshd /var/service/

useradd -m -G wheel,docker,video,audio,input,render,kvm -s /bin/bash alice
passwd alice
```

### Command Mapping

| NixOS | RUSTOS |
|-------|--------|
| `nixos-rebuild switch` | `xbps-install -Su` (update) + manual config |
| `nix-env -iA nixos.vim` | `xbps-install -S vim` |
| `nix-env -e vim` | `xbps-remove vim` |
| `nix-env -u` | `xbps-install -Su` |
| `nix search vim` | `xbps-query -Rs vim` |
| `nix-env -q` | `xbps-query -l` |
| `nix-collect-garbage -d` | `xbps-remove -OO` |
| `nix-shell -p vim` | `xbps-install -S vim` (permanent) or `rustos-shell vim` (temp) |
| `nix run nixpkgs#hello` | `xbps-install -S hello && hello` |
| `home-manager switch` | Manual dotfile management |

### Temporary Environments (nix-shell equivalent)

```bash
# NixOS: nix-shell -p python3 nodejs
# RUSTOS options:

# 1. Install temporarily, remove after
xbps-install -S python3 nodejs
# ... use them ...
xbps-remove -R python3 nodejs

# 2. Use rustos-shell (if available)
rustos-shell python3 nodejs -- python3 -c "print('hello')"

# 3. Use containers (podman/docker)
podman run -it --rm python:3.11 python3 -c "print('hello')"

# 4. Use distrobox for persistent dev environments
distrobox create -n dev -i docker.io/library/archlinux:latest
distrobox enter dev
```

### Python/Node/Rust Package Management

```nix
# NixOS: python3.withPackages (ps: [ ps.requests ])
# RUSTOS: Use language-native tools

# Python
xbps-install -S python3 python3-pip python3-virtualenv
python3 -m venv ~/.venvs/myproject
source ~/.venvs/myproject/bin/activate
pip install requests numpy

# Or use uv (fast, rust-based)
cargo install uv
uv venv && uv pip install requests numpy

# Node.js
xbps-install -S nodejs npm
# Or use fnm/volta for version management
curl -fsSL https://fnm.vercel.app/install | bash
fnm install 20
fnm use 20
npm install -g typescript

# Rust (pre-installed in RUSTOS)
rustup update
cargo install ripgrep fd-find bat eza

# Go
xbps-install -S go
go install github.com/user/repo@latest
```

---

## Configuration: configuration.nix → /etc/ Files

### File Mapping Table

| NixOS (configuration.nix) | RUSTOS (imperative files) |
|---------------------------|---------------------------|
| `networking.hostName` | `/etc/hostname` |
| `networking.hostId` | `/etc/hostid` (generate: `head -c 8 /dev/urandom \| xxd -p > /etc/hostid`) |
| `time.timeZone` | `/etc/localtime` (symlink to `/usr/share/zoneinfo/...`) |
| `i18n.defaultLocale` | `/etc/default/libc-locales` |
| `i18n.extraLocaleSettings` | `/etc/default/libc-locales` |
| `console.keyMap` | `/etc/rc.conf` (KEYMAP=) |
| `console.font` | `/etc/rc.conf` (FONT=) |
| `boot.loader.grub` | `/etc/default/grub` + `rustos-boot-update` |
| `boot.kernelPackages` | `rustos-kernel` (single hardened kernel) |
| `boot.initrd.kernelModules` | `/etc/rustos/mkinitcpio.conf` (MODULES=) |
| `fileSystems` | `/etc/fstab` |
| `swapDevices` | `/etc/fstab` (swap line) |
| `users.users.*` | `useradd`, `usermod`, `/etc/passwd`, `/etc/group` |
| `systemd.services.*` | `/etc/sv/*` (runit services) |
| `services.*` | Individual config files in `/etc/` |
| `environment.variables` | `/etc/environment`, `/etc/profile.d/*.sh` |
| `environment.etc."file".source` | Copy file to `/etc/file` |
| `system.activationScripts` | Custom scripts in `/etc/rustos/activate.d/` |

### Network Configuration

```nix
# NixOS: networking.networkmanager.enable = true;
# RUSTOS:
ln -s /etc/sv/NetworkManager /var/service/
# Configure via nmcli or nmtui
nmcli con add type ethernet ifname eth0 con-name wired
nmcli con up wired
```

```nix
# NixOS: networking.wireless.enable = true;
# RUSTOS:
xbps-install -S wpa_supplicant iwd
ln -s /etc/sv/wpa_supplicant /var/service/
# Or use NetworkManager (handles wifi)
```

```nix
# NixOS: networking.firewall.enable = true;
# RUSTOS:
xbps-install -S nftables
ln -s /etc/sv/nftables /var/service/
# Configure /etc/nftables.conf
```

### Users and Groups

```nix
# NixOS:
# users.users.alice = { isNormalUser = true; extraGroups = [ "wheel" ]; };
# RUSTOS:
useradd -m -G wheel,video,audio,input,render,kvm,docker,flatpak -s /bin/bash alice
passwd alice

# Sudo (NixOS: security.sudo.enable = true)
xbps-install -S sudo
echo "%wheel ALL=(ALL:ALL) ALL" > /etc/sudoers.d/wheel
```

### SSH Server

```nix
# NixOS: services.openssh.enable = true;
# RUSTOS:
xbps-install -S openssh
ln -s /etc/sv/sshd /var/service/
# Edit /etc/ssh/sshd_config
```

### Docker

```nix
# NixOS: virtualisation.docker.enable = true;
# RUSTOS:
xbps-install -S docker
ln -s /etc/sv/docker /var/service/
usermod -aG docker $USER
```

### Graphics/Display Manager

```nix
# NixOS:
# services.displayManager.sddm.enable = true;
# services.xserver.desktopManager.kde.enable = true;
# RUSTOS:
xbps-install -S sddm plasma-desktop
ln -s /etc/sv/sddm /var/service/
# Or for GNOME:
xbps-install -S gdm gnome
ln -s /etc/sv/gdm /var/service/
```

---

## Filesystem: Nix Store → Traditional FHS

### Path Mapping

| NixOS Path | RUSTOS Path |
|------------|-------------|
| `/nix/store/<hash>-pkg/bin/` | `/usr/bin/` |
| `/nix/store/<hash>-pkg/lib/` | `/usr/lib/` |
| `/nix/store/<hash>-pkg/include/` | `/usr/include/` |
| `/nix/store/<hash>-pkg/share/` | `/usr/share/` |
| `/nix/var/nix/profiles/` | N/A (no profiles) |
| `/run/current-system/` | N/A |
| `/etc` (symlinks to store) | `/etc` (real files) |
| `/root/.config/nixpkgs/` | `~/.config/` |
| `~/.nix-profile/` | N/A |

### Finding Files

```bash
# NixOS: readlink -f $(which vim)
# → /nix/store/abc123-vim-9.0/bin/vim

# RUSTOS: which vim
# → /usr/bin/vim

# Find package owning file:
# NixOS: nix path-info -r /nix/store/... 
# RUSTOS: xbps-query -o /usr/bin/vim
```

### Kernel and Initramfs

```nix
# NixOS: boot.kernelPackages = pkgs.linux_6_6;
# RUSTOS: Single kernel package
xbps-query -l | grep rustos-kernel
# rustos-kernel-6.6.xx_1

# Regenerate initramfs:
# NixOS: nixos-rebuild switch (automatic)
# RUSTOS:
rustos-mkinitcpio
rustos-boot-update
```

---

## Flakes vs xbps-src Templates

### Flake (NixOS)
```nix
# flake.nix
{
  description = "My system";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs = { self, nixpkgs }: {
    nixosConfigurations.machine = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [ ./configuration.nix ];
    };
  };
}
```

### xbps-src Template (RUSTOS/Void)
```bash
# void-packages/srcpkgs/myapp/template
# $ pkgname=myapp
# $ version=1.0.0
# $ revision=1
# $ fetch=https://github.com/user/myapp/archive/v$version.tar.gz
# $ checksum=sha256:abc123...
# $ depends="dep1 dep2"
# $ build_style=make
# $ configure_args="--prefix=/usr"
```

### Building Custom Packages

```bash
# NixOS: nix build .#packages.x86_64-linux.myapp
# RUSTOS:
cd /path/to/void-packages
./xbps-src pkg myapp
xi myapp  # Install from local repo
```

### Overlaying/Patching Packages

```nix
# NixOS: Overlay in configuration.nix
# nixpkgs.overlays = [ (self: super: { vim = super.vim.override { ... }; }) ];
```

```bash
# RUSTOS: Modify template directly or create local template
# 1. Copy template to local void-packages
cp -r void-packages/srcpkgs/vim local-void-packages/srcpkgs/vim
# 2. Edit local-void-packages/srcpkgs/vim/template
# 3. Build
./xbps-src -L local-void-packages pkg vim
```

---

## Migration Strategy

### Phase 1: Extract Configuration from NixOS

```bash
# On NixOS, document current state:
nixos-option -v > ~/nixos-config-dump.txt
nix-env -q --out-path > ~/nixos-packages.txt
systemctl list-unit-files --state=enabled > ~/nixos-services.txt
cat /etc/nixos/configuration.nix > ~/configuration.nix.backup
cat /etc/nixos/hardware-configuration.nix > ~/hardware-configuration.nix.backup
```

### Phase 2: Install RUSTOS Base

```bash
# Follow RUSTOS installation guide
# Install minimal base system
```

### Phase 3: Recreate Configuration Imperatively

```bash
# 1. Hostname, locale, timezone
echo "myhostname" > /etc/hostname
echo "en_US.UTF-8 UTF-8" > /etc/default/libc-locales
xbps-reconfigure -f glibc-locales
ln -sf /usr/share/zoneinfo/America/New_York /etc/localtime

# 2. Network
xbps-install -S NetworkManager
ln -s /etc/sv/NetworkManager /var/service/
# Configure via nmcli

# 3. Users
useradd -m -G wheel,video,audio,input,render,kvm,docker,flatpak -s /bin/bash $USER
passwd $USER

# 4. Packages (from nixos-packages.txt, map names)
#    Use xbps-query -Rs to find equivalents
xbps-install -S $(cat ~/mapped-packages.txt)

# 5. Services (from nixos-services.txt, map to runit)
#    Enable each: ln -s /etc/sv/<service> /var/service/

# 6. Bootloader
rustos-boot-update
```

### Phase 4: Dotfiles and User Config

```bash
# NixOS home-manager manages dotfiles declaratively
# RUSTOS: Manage manually or use a dotfile manager

# Options:
# 1. GNU Stow (simple)
stow -d ~/dotfiles -t ~ nvim bash git

# 2. chezmoi (declarative-ish)
chezmoi init --apply git@github.com:user/dotfiles.git

# 3. yadm (git-based)
yadm clone git@github.com:user/dotfiles.git

# 4. Manual symlinks
ln -sf ~/dotfiles/.bashrc ~/.bashrc
```

---

## Common Patterns Translation

### Development Environments

```nix
# NixOS: devShells in flake.nix
# devShells.x86_64-linux.default = pkgs.mkShell {
#   buildInputs = [ pkgs.nodejs pkgs.python3 pkgs.postgresql ];
# };
```

```bash
# RUSTOS: Use distrobox or direnv
# direnv + .envrc
echo 'use flake' > .envrc  # If using nix-direnv
# OR
echo 'PATH_add ./node_modules/.bin' > .envrc
echo 'export DATABASE_URL=postgresql://localhost/mydb' >> .envrc
direnv allow

# distrobox for full environments
distrobox create -n dev -i docker.io/library/archlinux:latest
distrobox enter dev
# Inside: pacman -S nodejs python postgresql
```

### Secrets Management

```nix
# NixOS: sops-nix, agenix
# RUSTOS:
# 1. SOPS + age (works anywhere)
sops -e -a age1... secrets.yaml > secrets.yaml.enc
# Decrypt in scripts: sops -d secrets.yaml.enc

# 2. pass (standard unix password manager)
pass insert ssh/github
pass show ssh/github

# 3. 1password-cli, bitwarden-cli
```

### System Rollbacks

```nix
# NixOS: nixos-rebuild switch --rollback
# RUSTOS:
# 1. Bootloader entries (keep old kernels)
rustos-boot-update  # Keeps previous kernel entries

# 2. Btrfs/ZFS snapshots (if using those filesystems)
#    timeshift, snapper, btrfs-assistant

# 3. Manual config backup before changes
cp -r /etc /etc.backup.$(date +%Y%m%d)
```

---

## Troubleshooting

### "Where is my package?"
```bash
# NixOS: nix-locate vim (needs nix-index)
# RUSTOS:
xbps-query -Rs vim          # Search repos
xbps-query -o /usr/bin/vim  # Who owns file
rustos-pkg search vim       # Search void-packages templates
```

### "Config not applying"
```bash
# NixOS: Rebuild applies atomically
# RUSTOS: Restart services manually
sv restart <service>
# Or reboot for kernel/core changes
```

### "Missing library / dependency hell"
```bash
# NixOS: Solved by store isolation
# RUSTOS:
# 1. Install missing deps
xbps-install -S <missing-lib>

# 2. Check LD_LIBRARY_PATH
ldd /usr/bin/myapp

# 3. Rebuild package if needed
./xbps-src pkg <package>
```

### "Can't reproduce build"
```bash
# NixOS: Hermetic builds
# RUSTOS: Use containers for reproducibility
podman run -it --rm -v $(pwd):/src rust:latest cargo build --release
```

---

## Quick Reference

```
NIXOS CONCEPT         →  RUSTOS EQUIVALENT
────────────────────────────────────────────────────────────
configuration.nix     →  /etc/ files + manual commands
nixos-rebuild switch  →  xbps-install -Su + config edits + service restarts
nix-env -i pkg        →  xbps-install -S pkg
nix-shell -p pkg      →  rustos-shell pkg (or install temporarily)
home-manager          →  chezmoi / stow / yadm / manual
flake.nix             →  void-packages templates + local repo
nix store             →  /usr, /lib, /etc (mutable)
rollbacks             →  Bootloader entries + filesystem snapshots
systemd services      →  runit services (/etc/sv/)
/etc (symlinks)       →  /etc (real files)
nix-collect-garbage   →  xbps-remove -OO
```

---

## Resources

- [RUSTOS Installation Guide](../installation.md)
- [RUSTOS Package Management](../package-management.md)
- [Void Linux Handbook](https://docs.voidlinux.org/) (RUSTOS base)
- [xbps Manual](https://man.voidlinux.org/xbps-install.1.html)
- [runit Documentation](http://smarden.org/runit/)
- [distrobox](https://distrobox.privatedns.org/) (for dev environments)
- [chezmoi](https://www.chezmoi.io/) (dotfile management)
- [NixOS Wiki](https://nixos.wiki/) (for reference)