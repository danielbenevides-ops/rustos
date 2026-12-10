# RUSTOS QEMU acceptance harness

Owned files: `scripts/qemu/**`, `tests/qemu/acceptance/**`, this document, plus
`.github/workflows/qemu-test.yml`. Never touch `mkiso`, `xbps-src`, `initramfs`,
other workflows, or `integration/**`. No commits/pushes are made by this workstream.

## What it does

Starts QEMU over a real serial PTY pipe (`-serial stdio`) with no daemon, no SSH,
and no dependency on `expect` or `paramiko`. After the guest login/shell prompt it
injects gate-specific commands that print explicit acceptance tokens **only after
real checks pass**. It then validates every required token, its order, absence of
fatal markers, process lifetime, and timeout. Any missing marker, out-of-order
evidence, fatal marker, timeout, or nonzero QEMU exit produces exit code nonzero
and `result.json` with `status: failed`.

Never counts ISO build, QEMU startup, headless `head` output, `--dry-run` xbps
output, or log printing as successful boot/install validation.

## Gate contract

| Gate | Required ordered markers |
|------|--------------------------|
| G4 | boot → interactive login/prompt → `RUSTOS_QEMU_G4_SHELL_OK` |
| G5 | G4 markers → `RUSTOS_QEMU_G5_RUNIT_OK` → `RUSTOS_QEMU_G5_DHCP_OK` |
| G6 | G5 markers → isolated-root xbps install → `RUSTOS_QEMU_G6_XBPS_INSTALL_OK` → isolated-root xbps remove → `RUSTOS_QEMU_G6_XBPS_REMOVE_OK` |
| G7 | G4+ passed on both BIOS and UEFI |

Markers can be overridden with `--marker NAME=REGEX`; names are `boot`, `access`,
`shell`, `runit`, `dhcp`, `xbps_install`, `xbps_remove`, plus control/fatal
patterns in `rustos_qemu/markers.py`.

## Requirements

- Python 3.10+ (stdlib only).
- QEMU (`qemu-system-x86_64`) for real runs.
- For UEFI: OVMF_CODE.fd and OVMF_VARS.fd. UEFI_VARS is copied per run.
- On Linux, KVM/WHPX/HVF can be requested; TCG is the portable fallback.
- `--cpu host` is rejected with TCG.

A current ISO exists locally at
`mkiso-rust/rust_faithful/rustos-live-x86_64-20261209.iso`, but this Windows host
has no QEMU/OVMF/KVM, so real guest integration is intentionally **not run here**.
Real runs require a Linux/KVM host or Windows+QEMU+OVMF.

## Examples

```
# G4 UEFI with discovered OVMF firmware
python scripts/qemu/qemu_runner.py \
  --iso mkiso-rust/rust_faithful/rustos-live-x86_64-20261209.iso \
  --gate G4 --firmware uefi --timeout 300 --login-timeout 45

# G5 runit+DHCP
python scripts/qemu/qemu_runner.py \
  --iso ...iso --gate G5 --firmware uefi --timeout 300

# G6 real install/remove into an isolated guest root
python scripts/qemu/qemu_runner.py \
  --iso ...iso --gate G6 --firmware uefi --timeout 600 \
  --xbps-package busybox --xbps-repository file:///isolated-test-repository

# BIOS
python scripts/qemu/qemu_runner.py \
  --iso ...iso --gate G4 --firmware bios --timeout 300

# G7: pass both firmwares at G4; exit nonzero unless both pass
python scripts/qemu/qemu_runner.py --iso ...iso --gate G4 --firmware both --timeout 300
```

Use `RUSTOS_QEMU_LOGIN_PASSWORD` when the guest asks for a password. Never supply
it on the command line.

## Validate a recorded serial log without QEMU

```
python scripts/qemu/qemu_runner.py --validate-log tests/qemu/acceptance/fixtures/g6-real.log --gate G6
```
This explicitly is **not** a QEMU guest run and never fabricates integration
evidence. A dry-run log (`g6-dry-run.log`) is correctly rejected even though it
contains install/remove markers.

## Run the portable self-tests (no QEMU)

```
python -m unittest discover -s tests/qemu/acceptance -p 'test_*.py' -v
```

Tests cover fake-runner timeout, early QEMU exit, kernel panic, missing shell
marker, marker ordering, dry-run rejection, real G6 acceptance, and recorded-log
validation.

## Exit codes

- 0: all requested gates passed for requested firmware(s)
- 1: acceptance failed (missing/ordered marker, timeout, fatal marker, etc.)
- 2: configuration/input error (missing QEMU, firmware, ISO, bad markers)
- 3: internal harness error

Artifacts are written under `--artifact-dir/<run-id>/<firmware>/`, with
`serial.log` and `result.json`.

## Integration-status distinction

These self-tests validate only the harness against fake logs. Guest boot/login,
runit/DHCP, and XBPS install/remove remain unrun until QEMU/OVMF artifacts are
available on a capable host. Do not interpret a passing self-test or workflow
syntax check as guest success.
