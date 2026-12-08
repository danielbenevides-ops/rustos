# Video Tutorial Scripts

## Overview

This document contains scripts for screen recording + narration videos covering RUSTOS installation, configuration, and usage. Each script includes:
- **Scene**: What to show on screen
- **Narration**: What to say
- **Duration**: Estimated time
- **Key commands**: Commands to demonstrate

---

## Video 1: RUSTOS Installation Walkthrough (15-20 min)

### Target Audience
New users, Linux beginners migrating from other distros

### Prerequisites
- RUSTOS ISO downloaded
- USB drive (4GB+)
- Target machine (VM or bare metal)

### Script

| Scene | Narration | Duration | Key Commands |
|-------|-----------|----------|--------------|
| **Intro** (title card) | "Welcome to RUSTOS installation. RUSTOS is a rolling-release distribution based on Void Linux, featuring xbps package manager, runit init system, and a hardened kernel." | 30s | — |
| **Download & Verify** | "Download the ISO from rustos.org. Verify the checksum: sha256sum rustos-<version>.iso. Compare with the signed checksums file." | 1min | `sha256sum rustos-*.iso` |
| **Create Bootable USB** | "Use dd on Linux: dd if=rustos.iso of=/dev/sdX bs=4M status=progress. On Windows, use Rufus or Ventoy." | 1min | `dd if=rustos.iso of=/dev/sdX bs=4M status=progress` |
| **Boot Menu** | "Boot from USB. Select 'RUSTOS Installer' for graphical install or 'RUSTOS (TTY)' for text mode." | 30s | — |
| **Keyboard & Locale** | "Select keyboard layout. Choose locale (en_US.UTF-8). Set timezone." | 1min | — |
| **Disk Partitioning** | "Choose partitioning: Auto (entire disk), Manual, or Dual-boot. For UEFI: create 512MB ESP, root, swap. For BIOS: MBR with /boot partition." | 3min | `cfdisk /dev/nvme0n1` |
| **Filesystem & Mount** | "Format root as ext4 (or btrfs/xfs). Mount root at /, ESP at /boot/efi. Create swap." | 2min | `mkfs.ext4 /dev/nvme0n1p2`, `mkswap /dev/nvme0n1p3` |
| **Base System Install** | "Select packages: base-system, rustos-kernel, linux-firmware, NetworkManager, sudo, vim. Install takes 2-5 minutes." | 3min | — |
| **User Setup** | "Create user, set password, add to groups: wheel, video, audio, input, render, kvm, docker, flatpak." | 1min | `useradd -m -G wheel,video,audio,input,render,kvm,docker,flatpak -s /bin/bash user` |
| **Bootloader** | "Install GRUB to ESP (UEFI) or MBR (BIOS). Run rustos-boot-update to generate config." | 2min | `rustos-boot-update` |
| **First Boot** | "Reboot, remove USB. Login. Run xbps-install -Su to update. Enable services: NetworkManager, sshd, docker." | 2min | `xbps-install -Su`, `ln -s /etc/sv/NetworkManager /var/service/` |
| **Outro** | "Installation complete! Check the handbook at docs.rustos.org. Join our community on Matrix/Discord." | 30s | — |

### Recording Tips
- Record at 1080p60 or 4K30
- Use OBS Studio with separate audio track
- Zoom in on terminal text (150% scale)
- Add chapter markers in description

---

## Video 2: Package Management with xbps (10-12 min)

### Target Audience
Users familiar with apt/dnf/pacman

### Script

| Scene | Narration | Duration | Key Commands |
|-------|-----------|----------|--------------|
| **Intro** | "xbps is RUSTOS's package manager. Fast, secure, with dependency resolution and signed packages." | 20s | — |
| **Repositories** | "Repos in /usr/share/xbps.d/ (system) and /etc/xbps.d/ (user). Add custom repos with .conf files." | 1min | `cat /etc/xbps.d/rustos.conf` |
| **Update System** | "xbps-install -S updates repo index. xbps-install -Su upgrades all packages. Always run together." | 1min | `xbps-install -Su` |
| **Install Package** | "xbps-install -S package-name. Install local .xbps file: xbps-install ./pkg.xbps" | 1min | `xbps-install -S vim`, `xbps-install ./pkg.xbps` |
| **Search & Info** | "xbps-query -Rs searches repos. xbps-query -R shows remote info. xbps-query -p shows installed info." | 1min | `xbps-query -Rs vim`, `xbps-query -R vim`, `xbps-query -p vim` |
| **List & Files** | "xbps-query -l lists installed. xbps-query -f lists files in package. xbps-query -o finds owner of file." | 1min | `xbps-query -l`, `xbps-query -f vim`, `xbps-query -o /usr/bin/vim` |
| **Remove Package** | "xbps-remove pkg removes. xbps-remove -R removes with deps. xbps-remove -Oo removes orphans." | 1min | `xbps-remove vim`, `xbps-remove -R vim`, `xbps-remove -Oo` |
| **Hold/Pin** | "Hold packages: echo 'pkg' >> /etc/xbps.d/hold.conf. Or use ignorepkg in repo conf." | 30s | `echo "linux" >> /etc/xbps.d/hold.conf` |
| **Verify & Repair** | "xbps-pkgdb -a verifies all. xbps-pkgdb -d fixes broken deps. xbps-install -f reinstalls." | 1min | `xbps-pkgdb -a`, `xbps-pkgdb -d` |
| **Cache & Cleanup** | "xbps-remove -O cleans cache. xbps-remove -OO cleans all. Cache in /var/cache/xbps/" | 30s | `xbps-remove -O`, `xbps-remove -OO` |
| **Outro** | "See man xbps-install, xbps-query, xbps-remove. Handbook has full reference." | 20s | — |

---

## Video 3: Service Management with runit (8-10 min)

### Target Audience
systemd users learning runit

### Script

| Scene | Narration | Duration | Key Commands |
|-------|-----------|----------|--------------|
| **Intro** | "runit is RUSTOS's init system. Simple, reliable, Unix philosophy. Services are directories with run scripts." | 30s | — |
| **Service Structure** | "Each service in /etc/sv/name/. Contains run (start), finish (stop), conf (env), check (health)." | 1min | `ls /etc/sv/sshd/` |
| **Enable/Disable** | "Enable: ln -s /etc/sv/name /var/service/. Disable: rm /var/service/name. Symlink = enabled." | 1min | `ln -s /etc/sv/sshd /var/service/`, `rm /var/service/sshd` |
| **Control Commands** | "sv up/down/restart/status/once/pause/cont/term/kill/hup/usr1/usr2/check" | 1min | `sv up sshd`, `sv status sshd` |
| **Logs** | "Logs in /var/log/name/current. sv log name follows. Use tail -f for live view." | 30s | `tail -f /var/log/sshd/current`, `sv log sshd` |
| **Create Custom Service** | "Create /etc/sv/myapp/run with #!/bin/sh and exec. Make executable. Enable with symlink." | 2min | `cat > /etc/sv/myapp/run << 'EOF'\n#!/bin/sh\nexec myapp 2>&1\nEOF`, `chmod +x /etc/sv/myapp/run` |
| **Runlevels** | "runit has one runlevel (default 2). All enabled services start in parallel. No targets." | 30s | `runlevel` |
| **Debugging** | "Run script manually: /etc/sv/name/run. Check exit codes. sv status shows PID, uptime." | 1min | `/etc/sv/sshd/run`, `sv status sshd` |
| **Outro** | "man runsv, man sv, man runsvdir. Handbook chapter on service management." | 20s | — |

---

## Video 4: Desktop Setup: niri + waybar + yamiwall (12-15 min)

### Target Audience
Wayland users, ricers, customization enthusiasts

### Script

| Scene | Narration | Duration | Key Commands |
|-------|-----------|----------|--------------|
| **Intro** | "RUSTOS desktop: niri (scrollable-tiling Wayland compositor), waybar (status bar), yamiwall (wallpaper daemon)." | 30s | — |
| **Install Packages** | "xbps-install -S niri waybar yamiwall foot alacritty fuzzel mako swaylock-effects grim slurp" | 1min | `xbps-install -S niri waybar yamiwall foot alacritty fuzzel mako swaylock-effects grim slurp` |
| **Enable Services** | "Enable seatd, dbus, wireplumber for Wayland. User services via shepherd or autostart." | 1min | `ln -s /etc/sv/seatd /var/service/`, `ln -s /etc/sv/dbus /var/service/`, `ln -s /etc/sv/wireplumber /var/service/` |
| **niri Config** | "Config at ~/.config/niri/config.kdl. Keybinds, workspaces, outputs, animations, gaps." | 3min | `cat ~/.config/niri/config.kdl` |
| **waybar Config** | "JSON config + CSS styling. Modules: workspaces, clock, battery, network, audio, custom scripts." | 3min | `cat ~/.config/waybar/config`, `cat ~/.config/waybar/style.css` |
| **yamiwall Setup** | "Wallpaper daemon. Add directories: yamiwall-ctl add ~/Pictures/wallpapers. Set interval." | 1min | `yamiwall-ctl add ~/Pictures/wallpapers`, `yamiwall-ctl set-interval 300` |
| **Terminal & Launcher** | "foot/alacritty/kitty configs. fuzzel for app launcher. Configure themes, fonts." | 2min | `cat ~/.config/foot/foot.ini` |
| **Notifications & Lock** | "mako for notifications. swaylock-effects for lock screen. Configure themes." | 1min | `cat ~/.config/mako/config`, `cat ~/.config/swaylock/config` |
| **Fonts & Themes** | "JetBrains Mono Nerd Font. GTK theme via nwg-look or gtk3/4 settings. Qt via qt6ct." | 1min | `fc-cache -fv`, `nwg-look`, `qt6ct` |
| **Session Start** | "Add to ~/.bash_profile or use greetd/tuigreet. Start niri with dbus-run-session." | 1min | `dbus-run-session niri` |
| **Outro** | "Dotfiles at github.com/rustos/desktop-rice. Share your rice on r/unixporn!" | 20s | — |

---

## Video 5: Building Packages with xbps-src (15-20 min)

### Target Audience
Developers, packagers, AUR/COPR users

### Script

| Scene | Narration | Duration | Key Commands |
|-------|-----------|----------|--------------|
| **Intro** | "xbps-src builds packages in clean chroot. Templates are shell scripts. Similar to PKGBUILD but stricter." | 30s | — |
| **Setup void-packages** | "git clone void-packages. Run ./xbps-src binary-bootstrap. Creates base chroot." | 2min | `git clone https://github.com/void-linux/void-packages`, `./xbps-src binary-bootstrap` |
| **Template Structure** | "srcpkgs/<name>/template. Variables: version, revision, fetch, checksum, depends, build_style." | 2min | `cat void-packages/srcpkgs/hello/template` |
| **Build Styles** | "gnu-configure, cmake, meson, cargo, go, python, perl, make, none. Each has defaults." | 2min | — |
| **Build Package** | "./xbps-src pkg <name>. Builds in chroot, creates .xbps in hostdir/binpkgs/" | 1min | `./xbps-src pkg hello` |
| **Install Local** | "xi <name> installs from local repo. Or xbps-install ./hostdir/binpkgs/hello-*.xbps" | 30s | `xi hello` |
| **Update Template** | "Bump version, update checksum (xbps-src fetch), rebuild. Create PR to void-packages." | 2min | `./xbps-src fetch hello`, `./xbps-src pkg hello` |
| **Dependencies** | "depends= runtime deps. build_depends= build-time only. hostmakedepends= tools needed on host." | 1min | — |
| **Subpackages** | "Split packages: subpackages= 'libfoo-devel:usr/include usr/lib/pkgconfig libfoo-libs:usr/lib/libfoo.so.*'" | 2min | — |
| **Testing & Lint** | "./xbps-src lint <name>. Check for common issues. Run test suite if available." | 1min | `./xbps-src lint hello` |
| **Local Repo** | "xbps-rindex -a hostdir/binpkgs/*.xbps. Add to /etc/xbps.d/local.conf" | 1min | `xbps-rindex -a hostdir/binpkgs/*.xbps` |
| **Outro** | "Full guide in xbps-template-guide.md. void-packages CONTRIBUTING.md for PR process." | 20s | — |

---

## Video 6: Kernel Development & Customization (10-12 min)

### Target Audience
Kernel developers, power users

### Script

| Scene | Narration | Duration | Key Commands |
|-------|-----------|----------|--------------|
| **Intro** | "RUSTOS uses a custom hardened kernel based on linux-hardened. Rust-for-Linux modules enabled." | 30s | — |
| **Kernel Config** | "Config at /proc/config.gz. Rust modules: CONFIG_RUST=y. Hardening: CONFIG_HARDENED_USERCOPY, CONFIG_FORTIFY_SOURCE, etc." | 2min | `zcat /proc/config.gz | grep -E 'RUST|HARDEN|FORTIFY'` |
| **Build Custom Kernel** | "Clone rustos-kernel repo. Edit config. Run make. Install with xbps-create or make install." | 3min | `git clone https://github.com/rustos/kernel`, `make menuconfig`, `make -j$(nproc)` |
| **Kernel Parameters** | "Edit /etc/default/grub. GRUB_CMDLINE_LINUX_DEFAULT. Run rustos-boot-update." | 1min | `nano /etc/default/grub`, `rustos-boot-update` |
| **Initramfs** | "rustos-mkinitcpio regenerates. Config at /etc/rustos/mkinitcpio.conf. MODULES, HOOKS, FILES." | 2min | `rustos-mkinitcpio`, `cat /etc/rustos/mkinitcpio.conf` |
| **Rust Modules** | "Build Rust kernel modules. cargo build --target=x86_64-unknown-linux-gnu. Load with insmod." | 2min | `cargo build --target=x86_64-unknown-linux-gnu`, `insmod target/.../mymodule.ko` |
| **Debugging** | "kgdb, kdump, ftrace. boot params: loglevel=7 debug ignore_loglevel. dmesg, journalctl -k." | 1min | `dmesg -T | head -50` |
| **Outro** | "Kernel repo: github.com/rustos/kernel. Report bugs on GitHub. Join #rustos-kernel on Matrix." | 20s | — |

---

## Video 7: Container Deployment with Podman (8-10 min)

### Target Audience
DevOps, developers, server admins

### Script

| Scene | Narration | Duration | Key Commands |
|-------|-----------|----------|--------------|
| **Intro** | "RUSTOS includes Podman for rootless containers. No daemon, systemd-free, OCI compatible." | 30s | — |
| **Install & Setup** | "xbps-install -S podman. Enable socket: ln -s /etc/sv/podman /var/service/ (optional)." | 1min | `xbps-install -S podman`, `ln -s /etc/sv/podman /var/service/` |
| **Rootless Config** | "Configure /etc/subuid, /etc/subgid. Enable user namespace: echo 'user.max_user_namespaces=15000' > /etc/sysctl.d/userns.conf" | 1min | `cat /etc/subuid`, `sysctl --system` |
| **Pull & Run** | "podman pull docker.io/library/alpine:latest. podman run -it alpine sh. Port mapping: -p 8080:80" | 1min | `podman pull alpine`, `podman run -it alpine sh`, `podman run -d -p 8080:80 nginx` |
| **Podman Compose** | "podman-compose for multi-container. docker-compose.yml compatible. podman-compose up -d" | 1min | `podman-compose up -d` |
| **Volumes & SELinux** | "Named volumes: podman volume create data. Mount: -v data:/data. SELinux: :Z for private, :z for shared." | 1min | `podman volume create data`, `podman run -v data:/data:Z alpine` |
| **Auto-start Containers** | "Generate systemd unit: podman generate systemd --name container > /etc/sv/mycontainer/run. Edit to run podman directly." | 1min | `podman generate systemd --name web > /etc/sv/web/run` |
| **Build Images** | "Containerfile (Dockerfile compatible). podman build -t myapp . Push to registry: podman push" | 1min | `podman build -t myapp .`, `podman push myapp registry.example.com/myapp` |
| **Outro** | "Podman docs: podman.io. RUSTOS container guide in handbook." | 20s | — |

---

## Video 8: System Administration & Maintenance (10-12 min)

### Target Audience
Sysadmins, power users

### Script

| Scene | Narration | Duration | Key Commands |
|-------|-----------|----------|--------------|
| **Intro** | "Daily/weekly/monthly maintenance tasks for RUSTOS." | 20s | — |
| **Updates** | "Weekly: xbps-install -Su. Read rustos-news first. Reboot on kernel update. Check .new config files." | 2min | `rustos-news`, `xbps-install -Su`, `find /etc -name "*.new"` |
| **Cleanup** | "xbps-remove -Oo removes orphans. xbps-remove -OO cleans all cache. journalctl --vacuum-time=2weeks" | 1min | `xbps-remove -Oo`, `xbps-remove -OO`, `journalctl --vacuum-time=2weeks` |
| **Health Checks** | "xbps-pkgdb -a verifies packages. smartctl -a checks disks. dmesg -T | grep -i error" | 1min | `xbps-pkgdb -a`, `smartctl -a /dev/nvme0n1` |
| **Backup** | "timeshift for Btrfs/ZFS snapshots. rsync for /etc, /home. borg/backrest for encrypted remote backup." | 2min | `timeshift --create`, `rsync -av /etc /home /backup/` |
| **Logs** | "sv log service. journalctl / rustos-journal. /var/log/xbps.log. coredumpctl list" | 1min | `sv log sshd`, `rustos-journal -u sshd`, `coredumpctl list` |
| **Performance** | "htop, iotop, iftop. sysctl tuning: vm.swappiness=10, vm.vfs_cache_pressure=50" | 1min | `htop`, `sysctl vm.swappiness=10` |
| **Security** | "AppArmor profiles: aa-status. Landlock sandboxing. rustos-audit for security audit." | 1min | `aa-status`, `rustos-audit` |
| **Boot Issues** | "Chroot from live ISO: mount, bind, xchroot. Reinstall GRUB. Regenerate initramfs." | 1min | `xchroot /mnt`, `grub-install...`, `rustos-mkinitcpio` |
| **Outro** | "Automation: cronie for scheduled tasks. rustos-maintain script (if available)." | 20s | — |

---

## Production Notes

### Recording Setup
- **Resolution**: 1920x1080 (1080p) minimum, 3840x2160 (4K) preferred
- **Frame Rate**: 60 fps for smooth terminal interaction
- **Audio**: Separate track, 48kHz, noise gate, compressor
- **Terminal**: 150% zoom, high contrast theme (Dracula, Nord, or Catppuccin)
- **Editor**: neovim/helix with line numbers, syntax highlighting

### Post-Production
- Add chapter markers (YouTube timestamps)
- Zoom/pan on terminal output for readability
- Add command overlays for key commands
- Background music: low volume, lo-fi/ambient
- Intro/outro cards with RUSTOS branding
- Subtitles/captions for accessibility

### Distribution
- YouTube: RUSTOS Official channel
- PeerTube: rustos.video (self-hosted)
- Odysee/LBRY: backup
- Website: Embed in docs.rustos.org/tutorials/
- GitHub: Release assets with each version

### Localization
- Scripts written for English narration
- Community translations welcome
- Subtitle files (.srt) per language
- Consider dubbing for major languages (ES, PT, FR, DE, JA, ZH, KO)

---

## Script Template for New Videos

```markdown
## Video N: Title (X-Y min)

### Target Audience
Who this is for

### Prerequisites
What viewer needs

### Script

| Scene | Narration | Duration | Key Commands |
|-------|-----------|----------|--------------|
| **Section** | "What to say" | Xmin | `command` |

### Recording Tips
Specific tips for this video

### Post-Production Notes
Editing notes
```

---

*Last Updated: 2026-12-08*
*Version: 1.0*