# RUSTOS Installation Walkthrough — Video Tutorial Script (10 min)

---

## Metadata
- **Title:** Installing RUSTOS — Complete Walkthrough
- **Duration:** 10 minutes
- **Target Audience:** New users, Linux beginners
- **Prerequisites:** USB drive (4GB+), internet connection
- **Script Version:** 1.0

---

## Structure Overview
| Segment | Time | Content |
|---------|------|---------|
| 0:00–1:00 | Intro & ISO Download |
| 1:00–2:30 | Verify Checksums (SHA256, GPG) |
| 2:30–4:00 | Write to USB (dd, Rufus, Ventoy) |
| 4:00–5:00 | BIOS vs UEFI Boot |
| 5:00–6:30 | Partitioning (Manual/Auto) |
| 6:30–8:00 | User Creation, Root Password |
| 8:00–9:00 | Network Configuration |
| 9:00–10:00 | Bootloader Installation & Reboot |

---

## Segment 1: Introduction & ISO Download (0:00–1:00)

### Narration
> "Welcome to the RUSTOS installation walkthrough. I'm [name], and in the next ten minutes we'll take a fresh machine from zero to a fully working RUSTOS desktop. RUSTOS is a Rust-first Linux distribution built on Void Linux's xbps package manager, featuring a modern Wayland desktop with niri, Wayland-native tooling, and a focus on memory safety. Let's start by getting the installation media."

### Screen Recording Cues
- [ ] Show RUSTOS website (rustos.org) — highlight "Download" button
- [ ] Show ISO list: `rustos-1.0-x86_64.iso`, `rustos-1.0-aarch64.iso`
- [ ] Click download, show browser download progress
- [ ] Mention torrent/mirror options for slow connections

### Commands to Run
```bash
# On Linux/macOS — download with curl (resume support)
curl -LO https://releases.rustos.org/1.0/rustos-1.0-x86_64.iso

# On Windows (PowerShell)
Invoke-WebRequest -Uri "https://releases.rustos.org/1.0/rustos-1.0-x86_64.iso" -OutFile "rustos-1.0-x86_64.iso"
```

### Expected Output
```
rustos-1.0-x86_64.iso        100%[===================>]   1.2G  45MB/s    in 28s
2024-01-15 14:32:10 (45.2 MB/s) - 'rustos-1.0-x86_64.iso' saved [1284512000/1284512000]
```

### Troubleshooting Tips
- **Slow download:** Use a mirror — `https://mirrors.rustos.org/1.0/rustos-1.0-x86_64.iso`
- **Corrupt download:** File size should be ~1.2 GB. Re-download if significantly different.
- **No internet on target machine:** Download on another machine, transfer via USB.

---

## Segment 2: Verify Checksums (SHA256, GPG) (1:00–2:30)

### Narration
> "Before writing the ISO to USB, we must verify its integrity. RUSTOS publishes SHA256 checksums and GPG signatures for every release. This protects against corrupted downloads and supply-chain attacks. We'll check both."

### Screen Recording Cues
- [ ] Open terminal in download directory
- [ ] Show `sha256sum.txt` and `sha256sum.txt.sig` on website
- [ ] Run sha256sum verification
- [ ] Show GPG key import and signature verification

### Commands to Run
```bash
# Download checksum files
curl -LO https://releases.rustos.org/1.0/sha256sum.txt
curl -LO https://releases.rustos.org/1.0/sha256sum.txt.sig

# Verify SHA256
sha256sum -c sha256sum.txt 2>&1 | grep rustos-1.0-x86_64.iso

# Import RUSTOS signing key (first time only)
gpg --keyserver keyserver.ubuntu.com --recv-keys 0xDEADBEEFCAFEBABE

# Verify GPG signature
gpg --verify sha256sum.txt.sig sha256sum.txt
```

### Expected Output
```
# SHA256 verification
rustos-1.0-x86_64.iso: OK

# GPG verification
gpg: Signature made Tue Jan 15 14:30:00 2024 UTC
gpg:                using RSA key DEADBEEFCAFEBABE
gpg: Good signature from "RUSTOS Release Engineering <release@rustos.org>" [ultimate]
```

### Troubleshooting Tips
- **SHA256 mismatch:** Delete ISO, re-download, re-verify. Do not proceed with bad checksum.
- **GPG key not found:** Try alternate keyservers: `keys.openpgp.org`, `pgp.mit.edu`
- **GPG "BAD signature":** Download compromised — do not use. Report to security@rustos.org
- **Windows:** Use `CertUtil -hashfile rustos-1.0-x86_64.iso SHA256` and compare manually.

---

## Segment 3: Write to USB (dd, Rufus, Ventoy) (2:30–4:00)

### Narration
> "With a verified ISO, we write it to a USB drive. Three common tools: `dd` on Linux/macOS, Rufus on Windows, and Ventoy for multi-boot setups. Choose one — all produce a bootable RUSTOS USB."

### Screen Recording Cues
- [ ] **Linux/macOS:** Show `lsblk` to identify USB device (`/dev/sdX`)
- [ ] **Linux/macOS:** Run `dd` with progress bar
- [ ] **Windows:** Open Rufus, select ISO, show "DD Image" mode
- [ ] **Ventoy:** Show Ventoy UI, drag-and-drop ISO

### Commands to Run
```bash
# Linux/macOS — IDENTIFY USB FIRST (REPLACE /dev/sdX!)
lsblk
# Example output shows /dev/sdb as 16GB USB

# Write with dd (status=progress requires coreutils 8.24+)
sudo dd if=rustos-1.0-x86_64.iso of=/dev/sdX bs=4M status=progress conv=fsync

# macOS (use rdisk for speed)
sudo dd if=rustos-1.0-x86_64.iso of=/dev/rdiskX bs=4m status=progress
```

```powershell
# Windows — Rufus (GUI)
# 1. Download rufus.exe from rufus.ie
# 2. Run as Administrator
# 3. Device: [your USB]
# 4. Boot selection: rustos-1.0-x86_64.iso
# 5. Partition scheme: GPT (UEFI) or MBR (BIOS)
# 6. File system: leave default
# 7. START → "DD Image mode" → OK
```

```bash
# Ventoy (Linux/macOS/Windows)
# 1. Install Ventoy to USB: sudo ./VentoyWeb.sh  (or Ventoy2Disk.exe)
# 2. Copy ISO to USB like a regular file
# 3. Boot — Ventoy menu lists all ISOs on drive
```

### Expected Output
```
# dd example
1284512000 bytes (1.3 GB, 1.2 GiB) copied, 45.2 s, 28.4 MB/s
312+1 records in
312+1 records out
1284512000 bytes (1.3 GB, 1.2 GiB) copied, 45.3 s, 28.3 MB/s
```

### Troubleshooting Tips
- **Wrong device:** `dd` destroys data instantly. Triple-check `lsblk` output. Use `/dev/disk/by-id/` paths.
- **Permission denied:** Run with `sudo` or as Administrator.
- **USB not booting:** Try different USB port (USB 2.0 vs 3.0), re-write with Rufus "DD mode".
- **Ventoy not showing ISO:** Ensure ISO is on Ventoy partition (not EFI partition), refresh with `VentoyWeb.sh -u /dev/sdX`.

---

## Segment 4: BIOS vs UEFI Boot (4:00–5:00)

### Narration
> "Modern computers use UEFI; older ones use BIOS/CSM. RUSTOS supports both. The boot process differs slightly: UEFI boots `.efi` files from an EFI System Partition; BIOS boots from the MBR. Let's cover both so you know what to expect."

### Screen Recording Cues
- [ ] Show BIOS boot menu (F12, F8, Del) — select USB
- [ ] Show UEFI boot menu — select "UEFI: USB Drive"
- [ ] Show RUSTOS GRUB menu (both look identical)
- [ ] Mention: disable Secure Boot if it blocks boot (RUSTOS kernels are signed but some OEM keys conflict)

### Commands to Run
```bash
# Check current firmware mode (run from live USB after boot)
# UEFI
ls /sys/firmware/efi/efivars  # directory exists = UEFI

# BIOS
# directory does not exist = BIOS/CSM
```

### Expected Output
```
# UEFI system
ls: cannot access '/sys/firmware/efi/efivars': No such file or directory
# ^ This means BIOS/CSM

# UEFI system
efivar_1 efivar_2 ...  # directory exists with variables
```

### Troubleshooting Tips
- **Black screen on boot:** Try kernel parameter `nomodeset` (press `e` at GRUB, add to `linux` line)
- **Secure Boot violation:** Disable Secure Boot in UEFI settings, or enroll MOK (Machine Owner Key) for RUSTOS
- **USB not appearing in boot menu:** Enable "Legacy USB Support" in BIOS; try different port
- **GRUB not showing:** Re-write USB with correct partition scheme (GPT for UEFI, MBR for BIOS)

---

## Segment 5: Partitioning (Manual/Auto) (5:00–6:30)

### Narration
> "The installer launches into a text-mode menu. Partitioning is the step where most people pause. RUSTOS offers automatic partitioning (wipes disk, creates ESP, root, swap) and manual partitioning for custom layouts. We'll show both."

### Screen Recording Cues
- [ ] Boot into live USB → login as `root` (no password)
- [ ] Run `rustos-installer` (or `setup-rustos`)
- [ ] Show auto-partition flow: select disk → confirm wipe → done
- [ ] Show manual flow: `cfdisk` / `fdisk` → create ESP (512M, type EFI) → root (rest, type Linux filesystem) → optional swap
- [ ] Show `mkfs.fat -F32 /dev/sdX1` for ESP, `mkfs.btrfs /dev/sdX2` for root

### Commands to Run
```bash
# Auto-partition (interactive installer)
rustos-installer
# → Select "Automatic partitioning"
# → Select target disk (e.g., /dev/nvme0n1)
# → Confirm data loss
# → Done

# Manual partitioning (expert)
cfdisk /dev/nvme0n1
# 1. New → 512M → Type: EFI System Partition
# 2. New → remaining → Type: Linux filesystem (BTRFS recommended)
# 3. Write → Quit

# Format partitions
mkfs.fat -F32 /dev/nvme0n1p1   # ESP
mkfs.btrfs -L RUSTOS_ROOT /dev/nvme0n1p2  # Root

# Mount for installer
mount /dev/nvme0n1p2 /mnt
mkdir /mnt/boot
mount /dev/nvme0n1p1 /mnt/boot
```

### Expected Output
```
# mkfs.fat
mkfs.fat 4.2 (2021-01-31)
/dev/nvme0n1p1 has 64 heads and 32 sectors per track,
hidden sectors 0x0800;
logical sector size is 512
using 16384 clusters of 32KB each.

# mkfs.btrfs
btrfs-progs v6.7
Label:              RUSTOS_ROOT
UUID:               a1b2c3d4-e5f6-7890-abcd-ef1234567890
Node size:          16384
Sector size:        4096
Filesystem size:    476.43GiB
Block group profiles:
  Data:             single            8.00MiB
  Metadata:         DUP               1.00GiB
  System:           DUP               8.00MiB
```

### Troubleshooting Tips
- **Installer doesn't see disk:** Check `lsblk` — if `nvme` not listed, load `nvme` module: `modprobe nvme`
- **BTRFS not supported:** Use `mkfs.ext4` instead (installer supports both)
- **ESP too small:** Minimum 100MB, recommend 512MB for multiple kernels
- **Dual-boot:** Manual partitioning — shrink Windows partition first from Windows Disk Management

---

## Segment 6: User Creation, Root Password (6:30–8:00)

### Narration
> "After partitioning, the installer asks for root password and a regular user. RUSTOS follows the principle of least privilege: use your user account daily, `sudo` for admin tasks. The installer adds your user to `wheel`, `video`, `audio`, `input`, `network` groups automatically."

### Screen Recording Cues
- [ ] Show installer prompt: "Root password:" (hidden input)
- [ ] Show "Create user:" prompt
- [ ] Show groups assigned: `wheel,video,audio,input,network,storage,lp`
- [ ] Demonstrate `sudo -l` after first boot

### Commands to Run
```bash
# Inside installer (interactive)
# Root password: ********
# Confirm: ********
# Username: alice
# Password: ********
# Confirm: ********

# After first boot — verify
groups alice
sudo -l
```

### Expected Output
```
# groups alice
alice : wheel video audio input network storage lp

# sudo -l
User alice may run the following commands on rustos:
    (ALL) ALL
```

### Troubleshooting Tips
- **Forgot root password:** Boot with `init=/bin/sh`, remount `/ rw`, run `passwd root`
- **User not in wheel:** `usermod -aG wheel alice` (as root)
- **sudo not installed:** `xbps-install -S sudo` (as root)
- **TTY login fails:** Check `/etc/passwd` shell field — should be `/bin/bash` or `/bin/zsh`

---

## Segment 7: Network Configuration (8:00–9:00)

### Narration
> "Network setup happens near the end of installation. RUSTOS uses `dhcpcd` by default for wired connections — it just works. For Wi-Fi, you'll use `nmtui` (NetworkManager TUI) or `iwctl`. Let's configure both."

### Screen Recording Cues
- [ ] Show installer network step: "Configure network?" → Yes
- [ ] Show `dhcpcd` enabling: `ln -s /etc/sv/dhcpcd /var/service/`
- [ ] Show Wi-Fi via `nmtui`: Activate connection → select SSID → enter password
- [ ] Show `ip a` confirming IP address

### Commands to Run
```bash
# Wired (dhcpcd) — enable service
ln -s /etc/sv/dhcpcd /var/service/
sv up dhcpcd

# Wi-Fi — NetworkManager (if installed)
nmtui
# → Activate a connection → [SSID] → Enter password

# Verify
ip a
ping -c 3 rustos.org
```

### Expected Output
```
# ip a (example)
2: enp3s0: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500 qdisc fq_codel state UP group default qlen 1000
    link/ether aa:bb:cc:dd:ee:ff brd ff:ff:ff:ff:ff:ff
    inet 192.168.1.42/24 brd 192.168.1.255 scope global dynamic enp3s0
       valid_lft 86352sec preferred_lft 86352sec
    inet6 fe80::aabb:ccff:fedd:eeff/64 scope link
       valid_lft forever preferred_lft forever

# ping
PING rustos.org (203.0.113.10) 56(84) bytes of data.
64 bytes from 203.0.113.10: icmp_seq=1 ttl=54 time=12.3 ms
64 bytes from 203.0.113.10: icmp_seq=2 ttl=54 time=11.8 ms
64 bytes from 203.0.113.10: icmp_seq=3 ttl=54 time=12.1 ms
```

### Troubleshooting Tips
- **No IPv4 address:** `sv status dhcpcd` — if down, check `dmesg | grep -i eth` for driver issues
- **Wi-Fi not detected:** `rfkill list` — unblock with `rfkill unblock wifi`
- **NetworkManager vs dhcpcd conflict:** Disable one: `sv down dhcpcd` or `sv down NetworkManager`
- **Static IP:** Edit `/etc/dhcpcd.conf` — add `interface eth0\nstatic ip_address=192.168.1.100/24\nstatic routers=192.168.1.1\nstatic domain_name_servers=1.1.1.1 8.8.8.8`

---

## Segment 8: Bootloader Installation & Reboot (9:00–10:00)

### Narration
> "Final step: install the bootloader. On UEFI, we install GRUB to the ESP and create a NVRAM entry. On BIOS, we install to the MBR. The installer handles this automatically, but let's verify."

### Screen Recording Cues
- [ ] Show installer: "Install bootloader?" → Yes → Select disk (e.g., `/dev/nvme0n1`)
- [ ] Show UEFI: `grub-install --target=x86_64-efi --efi-directory=/boot --bootloader-id=RUSTOS`
- [ ] Show BIOS: `grub-install --target=i386-pc /dev/nvme0n1`
- [ ] Show `grub-mkconfig -o /boot/grub/grub.cfg`
- [ ] Reboot, remove USB, show first boot into RUSTOS desktop

### Commands to Run
```bash
# UEFI (run from chroot /mnt in installer, or after boot)
grub-install --target=x86_64-efi --efi-directory=/boot --bootloader-id=RUSTOS --recheck
grub-mkconfig -o /boot/grub/grub.cfg

# BIOS
grub-install --target=i386-pc /dev/nvme0n1
grub-mkconfig -o /boot/grub/grub.cfg

# Verify UEFI entry
efibootmgr -v | grep RUSTOS

# Reboot
reboot
```

### Expected Output
```
# grub-install (UEFI)
Installing for x86_64-efi platform.
Installation finished. No error reported.

# grub-mkconfig
Generating grub configuration file ...
Found linux image: /boot/vmlinuz-6.8.0-rustos1
Found initrd image: /boot/initramfs-6.8.0-rustos1.img
done

# efibootmgr -v
Boot0001* RUSTOS   HD(1,GPT,abc123...)/File(\EFI\RUSTOS\grubx64.efi)
```

### Troubleshooting Tips
- **"EFI variables not supported":** Boot in UEFI mode (not CSM), or use BIOS install
- **GRUB not showing menu:** Hold `Shift` during boot, or edit `/etc/default/grub`: `GRUB_TIMEOUT_STYLE=menu`
- **Dual-boot not detected:** `os-prober` must be installed — `xbps-install os-prober`, then re-run `grub-mkconfig`
- **Boot hangs at GRUB:** Try `grub-install --removable` for USB-installed systems

---

## Post-Video Resources

### Links to Show in Description
- RUSTOS Installation Guide: https://docs.rustos.org/installation
- Verify Checksums: https://releases.rustos.org/1.0/sha256sum.txt
- GPG Key: https://keys.rustos.org/rustos-release.asc
- Rufus: https://rufus.ie
- Ventoy: https://ventoy.net
- Dual-boot Guide: https://docs.rustos.org/dual-boot

### Common Issues FAQ
1. **"Installer freezes at partitioning"** — Usually NVMe driver; try `modprobe nvme` before installer
2. **"No Wi-Fi after install"** — Install `NetworkManager` and `networkmanager-qt` packages
3. **"GRUB shows Windows but won't boot"** — Disable Fast Startup in Windows, run `grub-mkconfig` again
4. **"Black screen after GRUB"** — Add `nomodeset` kernel param, install proper GPU driver post-install

---

## Production Notes
- **B-roll:** Close-ups of USB insertion, BIOS menu navigation, typing commands
- **Graphics:** Animated diagram of partition layout (ESP + root + swap)
- **Callouts:** "⚠️ DESTROYS DATA" on partitioning screen
- **Chapters:** Add YouTube timestamps for each segment
- **Thumbnail:** "Install RUSTOS in 10 Minutes" + USB + laptop + checkmark