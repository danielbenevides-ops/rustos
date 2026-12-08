# RUSTOS Package Management — Video Tutorial Script (8 min)

---

## Metadata
- **Title:** Mastering xbps — RUSTOS Package Management
- **Duration:** 8 minutes
- **Target Audience:** New RUSTOS users, Void Linux migrants
- **Prerequisites:** Working RUSTOS installation
- **Script Version:** 1.0

---

## Structure Overview
| Segment | Time | Content |
|---------|------|---------|
| 0:00–0:45 | Intro & xbps Philosophy |
| 0:45–2:00 | Install, Remove, Query Basics |
| 2:00–3:15 | Repository Management |
| 3:15–4:30 | Search & Dependency Resolution |
| 4:30–5:45 | Dry-run & Transaction Safety |
| 5:45–7:00 | Package Hold/Unhold |
| 7:00–8:00 | Advanced Tips & Troubleshooting |

---

## Segment 1: Introduction & xbps Philosophy (0:00–0:45)

### Narration
> "RUSTOS uses xbps — the X Binary Package System — originally from Void Linux. It's fast, parallel, and designed for correctness. Unlike apt or dnf, xbps uses a local SQLite database for instant queries, supports partial upgrades, and never breaks your system mid-transaction. Everything is a `.xbps` binary package. Let's master it."

### Screen Recording Cues
- [ ] Show `xbps-install --version`
- [ ] Show `/var/db/xbps/` directory structure
- [ ] Quick demo: `xbps-query -l | wc -l` (package count)

### Commands to Run
```bash
xbps-install --version
ls /var/db/xbps/
xbps-query -l | wc -l
```

### Expected Output
```
xbps-install, version 0.59.1
pkgdb  repodata
2847
```

### Troubleshooting Tips
- **xbps not found:** You're not on RUSTOS/Void — this tutorial is RUSTOS-specific
- **Database locked:** `rm -f /var/db/xbps/lock` (only if no xbps process running)

---

## Segment 2: Install, Remove, Query Basics (0:45–2:00)

### Narration
> "Three core commands: `xbps-install` to add, `xbps-remove` to delete, `xbps-query` to inspect. All require root for system changes. Let's walk through the daily driver workflow."

### Screen Recording Cues
- [ ] Install a package: `sudo xbps-install -S neovim`
- [ ] Show progress bar, download, unpack, configure
- [ ] Query installed: `xbps-query -l neovim`
- [ ] Query package info: `xbps-query -R neovim`
- [ ] Remove: `sudo xbps-remove neovim`
- [ ] Show orphans: `xbps-query -O`

### Commands to Run
```bash
# Sync repo index first (always do this!)
sudo xbps-install -S

# Install package
sudo xbps-install neovim

# Query local (installed)
xbps-query -l neovim
xbps-query -f neovim          # list files
xbps-query -x neovim          # show dependencies
xbps-query -X neovim          # show reverse deps

# Query remote (repository)
xbps-query -R neovim          # show repo info
xbps-query -Rs neovim         # search remote

# Remove package
sudo xbps-remove neovim

# Remove with dependencies (recursive)
sudo xbps-remove -R neovim

# Remove orphans (unused deps)
sudo xbps-remove -O
```

### Expected Output
```
# xbps-install -S
[*] Updating `https://repo.rustos.org/current/x86_64-repodata' ...
[*] Updated `https://repo.rustos.org/current/x86_64-repodata' (1247 packages)

# xbps-install neovim
[*] Installing neovim-0.10.1_1 ...
[*] neovim-0.10.1_1: extracting files...
[*] neovim-0.10.1_1: running post-install script...
[*] neovim-0.10.1_1: registering package...

# xbps-query -l neovim
ii neovim-0.10.1_1                Hyperextensible Vim-based text editor

# xbps-remove neovim
[*] Removing neovim-0.10.1_1 ...
[*] neovim-0.10.1_1: running pre-remove script...
[*] neovim-0.10.1_1: removing files...
[*] neovim-0.10.1_1: unregistering package...
```

### Troubleshooting Tips
- **"Package not found":** Run `xbps-install -S` first — repo index outdated
- **"Transaction aborted":** Another xbps process running? Check `ps aux | grep xbps`
- **Broken package:** `sudo xbps-install -f <pkg>` to force reinstall
- **Orphans not removing:** Some orphans are explicitly installed — check `xbps-query -m` (manual)

---

## Segment 3: Repository Management (2:00–3:15)

### Narration
> "RUSTOS ships with the main repository enabled. But you'll want multilib (32-bit), nonfree (proprietary), debug, or custom repos. xbps makes this trivial with `-R` flag or permanent config in `/etc/xbps.d/`."

### Screen Recording Cues
- [ ] Show `/etc/xbps.d/` — list `.conf` files
- [ ] Enable multilib: create `20-multilib.conf`
- [ ] Enable nonfree: create `30-nonfree.conf`
- [ ] Show custom repo syntax
- [ ] Run `xbps-install -S` to sync new repos

### Commands to Run
```bash
# List configured repos
ls /etc/xbps.d/

# Enable multilib (32-bit libs for Steam, Wine, etc.)
cat > /etc/xbps.d/20-multilib.conf << 'EOF'
repository=https://repo.rustos.org/current/multilib
EOF

# Enable nonfree (proprietary drivers, codecs)
cat > /etc/xbps.d/30-nonfree.conf << 'EOF'
repository=https://repo.rustos.org/current/nonfree
EOF

# Custom/local repo
cat > /etc/xbps.d/99-local.conf << 'EOF'
repository=file:///home/user/myrepo
EOF

# Sync all repos
sudo xbps-install -S

# Verify repos
xbps-query --repodata=20-multilib -Rs steam
xbps-query --repodata=30-nonfree -Rs nvidia
```

### Expected Output
```
# ls /etc/xbps.d/
00-main.conf  20-multilib.conf  30-nonfree.conf

# xbps-install -S
[*] Updating `https://repo.rustos.org/current/x86_64-repodata' ...
[*] Updated `https://repo.rustos.org/current/x86_64-repodata' (1247 packages)
[*] Updating `https://repo.rustos.org/current/multilib-repodata' ...
[*] Updated `https://repo.rustos.org/current/multilib-repodata' (312 packages)
[*] Updating `https://repo.rustos.org/current/nonfree-repodata' ...
[*] Updated `https://repo.rustos.org/current/nonfree-repodata' (89 packages)
```

### Troubleshooting Tips
- **Repo priority:** Files sorted alphanumerically — `00-main.conf` loads first. Higher numbers override.
- **Mirror selection:** Edit `00-main.conf` to use closer mirror: `repository=https://mirror.example.com/rustos/current`
- **Signed repos:** RUSTOS repos are signed. Custom repos need `signature=...` in `.conf` or `xbps-install --allow-untrusted`
- **Repo sync fails:** Check network, DNS, or try `xbps-install -S --repository-url=https://mirror.example.com/...`

---

## Segment 4: Search & Dependency Resolution (3:15–4:30)

### Narration
> "Finding packages is easy with `xbps-query -s` (local) and `-S` (remote). Dependency resolution is automatic — xbps builds a DAG and installs in topological order. Let's see it in action with a complex package like `rust-analyzer`."

### Screen Recording Cues
- [ ] Search local: `xbps-query -s rust`
- [ ] Search remote: `xbps-query -Rs rust-analyzer`
- [ ] Show dependency tree: `xbps-query -x rust-analyzer`
- [ ] Install with deps: `sudo xbps-install rust-analyzer`
- [ ] Show what would be installed (dry-run preview)

### Commands to Run
```bash
# Search installed packages (name only)
xbps-query -s rust

# Search remote (name + description)
xbps-query -Rs rust

# Search by file (what package owns /usr/bin/cargo?)
xbps-query -o /usr/bin/cargo

# Show dependencies (forward)
xbps-query -x rust-analyzer

# Show reverse dependencies (what needs this)
xbps-query -X openssl

# Install with full dependency resolution
sudo xbps-install rust-analyzer
```

### Expected Output
```
# xbps-query -Rs rust-analyzer
rust-analyzer-2024.01.15_1   Rust compiler frontend for IDEs
rust-analyzer-rust-src-2024.01.15_1   Rust source code for rust-analyzer

# xbps-query -x rust-analyzer
rust-analyzer-2024.01.15_1:
  libgit2-1.7.2_1
  libssh2-1.11.0_1
  openssl-3.2.1_1
  zlib-1.3.1_1
  ...

# xbps-install rust-analyzer
[*] Installing rust-analyzer-2024.01.15_1 ...
[*] Installing libgit2-1.7.2_1 ...
[*] Installing libssh2-1.11.0_1 ...
[*] rust-analyzer-2024.01.15_1: extracting files...
...
```

### Troubleshooting Tips
- **Dependency conflict:** `xbps-install -u` to upgrade all, then retry
- **Circular dependency:** Rare — report bug. Workaround: install one manually first
- **Missing dep in repo:** Check `xbps-query -Rs <dep>` — may be in multilib/nonfree
- **Version mismatch:** `xbps-query -R <pkg>` shows available version

---

## Segment 5: Dry-run & Transaction Safety (4:30–5:45)

### Narration
> "One of xbps's best features: dry-run. Before any transaction, preview exactly what will happen. Combined with atomic transactions — if anything fails, nothing is applied. Your system is never left half-upgraded."

### Screen Recording Cues
- [ ] Dry-run upgrade: `sudo xbps-install -nSu`
- [ ] Show output: packages to install, upgrade, remove, download size
- [ ] Dry-run install: `sudo xbps-install -n docker`
- [ ] Explain: `-n` = dry-run, `-u` = upgrade, `-S` = sync first
- [ ] Show transaction log: `/var/log/xbps.log`

### Commands to Run
```bash
# Dry-run full system upgrade
sudo xbps-install -nSu

# Dry-run install specific package
sudo xbps-install -n docker

# Dry-run remove with recursive deps
sudo xbps-remove -nR neovim

# Actual upgrade (after reviewing dry-run)
sudo xbps-install -Su

# View transaction log
less /var/log/xbps.log
```

### Expected Output
```
# xbps-install -nSu
[*] Dry-run mode: no changes will be made
[*] Updating `https://repo.rustos.org/current/x86_64-repodata' ...
[*] Calculating upgrades...
[*] The following 12 packages will be upgraded:
    glibc-2.38_1 -> 2.39_1
    gcc-13.2.0_1 -> 14.1.0_1
    linux-6.8.1_1 -> 6.9.0_1
    ...
[*] Download size: 245.3 MB
[*] Free space required: 42.1 MB
[*] Transaction would succeed
```

### Troubleshooting Tips
- **Dry-run shows "transaction would fail":** Usually held packages or conflicts — check `xbps-query -m`
- **Download fails mid-upgrade:** xbps resumes automatically on re-run
- **Power loss during upgrade:** xbps uses fsync + SQLite WAL — reboot and re-run `xbps-install -Su`
- **Verify integrity:** `xbps-pkgdb -a` audits all installed packages

---

## Segment 6: Package Hold/Unhold (5:45–7:00)

### Narration
> "Sometimes you need to pin a package — kernel for driver compatibility, glibc for proprietary software. xbps supports hold/unhold via `-m` flag. Held packages are excluded from upgrades but still participate in dependency resolution."

### Screen Recording Cues
- [ ] Hold kernel: `sudo xbps-install -m hold linux`
- [ ] Verify hold: `xbps-query -m hold`
- [ ] Attempt upgrade: `sudo xbps-install -Su` (shows kernel skipped)
- [ ] Unhold: `sudo xbps-install -m unhold linux`
- [ ] Show hold file: `/var/db/xbps/hold`

### Commands to Run
```bash
# Hold a package (prevent upgrades)
sudo xbps-install -m hold linux

# Hold multiple
sudo xbps-install -m hold linux linux-headers nvidia

# List held packages
xbps-query -m hold

# Unhold
sudo xbps-install -m unhold linux

# Show hold database
cat /var/db/xbps/hold
```

### Expected Output
```
# xbps-install -m hold linux
[*] Holding linux-6.8.1_1 ...

# xbps-query -m hold
linux-6.8.1_1

# xbps-install -Su (with hold)
[*] Calculating upgrades...
[*] The following 5 packages will be upgraded:
    glibc-2.38_1 -> 2.39_1
    ...
[*] Held packages (skipped):
    linux-6.8.1_1

# cat /var/db/xbps/hold
linux
```

### Troubleshooting Tips
- **Held package causes dep conflict:** Unhold, upgrade, re-hold. Or use `--ignore-conflicts` (risky).
- **Kernel hold but headers upgrade:** Hold both `linux` and `linux-headers`
- **Forget held packages:** `xbps-query -m hold` before every upgrade
- **Hold via config:** Add `hold=linux` to `/etc/xbps.d/99-hold.conf` for persistence across reinstalls

---

## Segment 7: Advanced Tips & Troubleshooting (7:00–8:00)

### Narration
> "Let's wrap up with power-user tricks: cleaning cache, verifying packages, building from source with xbps-src, and common fixes."

### Screen Recording Cues
- [ ] Clean cache: `sudo xbps-remove -O && sudo xbps-install -c`
- [ ] Verify all packages: `xbps-pkgdb -a`
- [ ] Reinstall broken: `sudo xbps-install -f $(xbps-pkgdb -a 2>&1 | grep broken | cut -d' ' -f1)`
- [ ] Show xbps-src for custom builds
- [ ] List manual vs auto installed: `xbps-query -m manual`

### Commands to Run
```bash
# Clean package cache (frees disk space)
sudo xbps-remove -O          # remove orphans
sudo xbps-install -c         # clean cached .xbps files

# Full cache clean (nuclear)
sudo rm -rf /var/cache/xbps/*

# Audit package database
xbps-pkgdb -a

# Fix broken packages
sudo xbps-install -f $(xbps-query -l | cut -d' ' -f2)

# List manually installed packages
xbps-query -m manual

# List auto-installed (dependencies)
xbps-query -m auto

# Show package size
xbps-query -s installed | awk '{print $2}' | xargs xbps-query -f | grep -E '^(Size|Package)' | paste - - | sort -k2 -hr | head -20
```

### Expected Output
```
# xbps-install -c
[*] Cleaning cache...
[*] Removed 1247 cached packages (2.3 GB freed)

# xbps-pkgdb -a
[*] Auditing package database...
[*] 2847 packages audited, 0 errors, 0 warnings

# xbps-query -m manual (first 10)
alsa-utils
bash
coreutils
docker
foot
git
neovim
niri
rust
waybar
```

### Troubleshooting Tips
- **Disk full:** `xbps-install -c` + `journalctl --vacuum-time=2weeks`
- **"Package X is broken":** `xbps-pkgdb -a` identifies, `xbps-install -f X` fixes
- **Key verification failed:** `xbps-install --allow-untrusted` (temporary) or update keys: `xbps-install -S xbps-triggers`
- **Slow mirrors:** Edit `/etc/xbps.d/00-main.conf` to use geographic mirror
- **Partial upgrade state:** Never do this. Always `xbps-install -Su` (full upgrade)

---

## Post-Video Resources

### Links to Show in Description
- xbps Manual: https://man.voidlinux.org/xbps-install.1
- RUSTOS Repository Structure: https://docs.rustos.org/repositories
- xbps-src Guide: https://docs.rustos.org/package-development
- Package Search Web UI: https://packages.rustos.org
- xbps Cheatsheet: https://docs.rustos.org/xbps-cheatsheet.pdf

### Common Issues FAQ
1. **"xbps-install: command not found"** — You're not on RUSTOS/Void
2. **"Repository signature verification failed"** — Run `xbps-install -S xbps-triggers` to update keys
3. **"Package foo not found"** — Enable multilib/nonfree repos, or check spelling with `xbps-query -Rs foo`
4. **"Transaction aborted: locked database"** — `rm /var/db/xbps/lock` (ensure no xbps running)
5. **"Held package blocking upgrade"** — `xbps-query -m hold` to list, then unhold as needed

---

## Production Notes
- **B-roll:** Terminal recording with `asciinema` or OBS
- **Graphics:** Animated DAG showing dependency resolution
- **Callouts:** "⚡ Atomic transactions = never broken" on transaction screen
- **Chapters:** YouTube timestamps for each command group
- **Thumbnail:** "Master xbps in 8 Minutes" + terminal + package boxes