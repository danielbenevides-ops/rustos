# Self-Hosted Runner Setup for RUSTOS CI/CD

This guide covers setting up self-hosted GitHub Actions runners with KVM support for QEMU testing.

## Requirements

### Hardware
- **CPU**: x86_64 with virtualization extensions (VT-x/AMD-V)
- **RAM**: Minimum 8 GB (16+ GB recommended for parallel tests)
- **Storage**: 50+ GB free space (ISOs, packages, cache)
- **Network**: Stable internet for GitHub connectivity

### Software
- **OS**: Ubuntu 22.04 LTS or later / Debian 12
- **Kernel**: 6.0+ with KVM modules loaded
- **Docker**: 24.0+ (for container-based runners)
- **QEMU**: 8.0+ with KVM acceleration
- **GitHub Actions Runner**: Latest stable

## Quick Setup (Ubuntu/Debian)

```bash
# 1. Install dependencies
sudo apt-get update
sudo apt-get install -y \
    qemu-system-x86 qemu-system-aarch64 qemu-system-riscv64 \
    ovmf \
    git curl jq \
    docker.io \
    build-essential \
    libvirt-daemon-system \
    virt-manager \
    bridge-utils

# 2. Enable KVM
sudo modprobe kvm_intel  # or kvm_amd
sudo usermod -aG kvm $USER
sudo usermod -aG libvirt $USER
sudo usermod -aG docker $USER
newgrp kvm

# 3. Verify KVM
kvm-ok
# Should output: "KVM acceleration can be used"

# 4. Create runner user (optional, for isolation)
sudo useradd -m -s /bin/bash -G kvm,libvirt,docker github-runner
sudo su - github-runner
```

## Runner Installation

```bash
# As github-runner user
cd ~
mkdir actions-runner && cd actions-runner

# Download latest runner
RUNNER_VERSION=$(curl -s https://api.github.com/repos/actions/runner/releases/latest | jq -r .tag_name | sed 's/v//')
curl -o actions-runner-linux-x64-${RUNNER_VERSION}.tar.gz -L \
    https://github.com/actions/runner/releases/download/v${RUNNER_VERSION}/actions-runner-linux-x64-${RUNNER_VERSION}.tar.gz

# Verify checksum
echo "$(curl -s https://github.com/actions/runner/releases/download/v${RUNNER_VERSION}/SHA256SUMS | grep linux-x64)" | sha256sum -c

# Extract
tar xzf actions-runner-linux-x64-${RUNNER_VERSION}.tar.gz

# Configure (replace with your values)
./config.sh --url https://github.com/rustos/rustos --token YOUR_RUNNER_TOKEN \
    --name rustos-kvm-runner \
    --labels self-hosted,linux,kvm,x86_64,aarch64,riscv64 \
    --work _work \
    --unattended
```

## Systemd Service

```bash
# Install as service
sudo ./svc.sh install github-runner
sudo ./svc.sh start

# Check status
sudo systemctl status actions.runner.rustos-rustos.rust-os-kvm-runner.service
```

## Runner Labels

Configure these labels in the runner configuration for proper job routing:

| Label | Purpose |
|-------|---------|
| `self-hosted` | Required for self-hosted jobs |
| `linux` | Linux OS |
| `kvm` | KVM acceleration available |
| `x86_64` | x86_64 architecture |
| `aarch64` | ARM64 architecture (if supported) |
| `riscv64` | RISC-V 64-bit (if supported) |
| `gpu` | GPU passthrough (optional) |

## QEMU/KVM Configuration

### UEFI Firmware
```bash
# OVMF for x86_64
sudo apt-get install -y ovmf
# Files: /usr/share/OVMF/OVMF_CODE.fd, /usr/share/OVMF/OVMF_VARS.fd

# AAVMF for aarch64
sudo apt-get install -y qemu-efi-aarch64
# Files: /usr/share/AAVMF/AAVMF_CODE.fd, /usr/share/AAVMF/AAVMF_VARS.fd

# OpenSBI for riscv64
sudo apt-get install -y opensbi
# Files: /usr/lib/riscv64-linux-gnu/opensbi/generic/fw_jump.elf
```

### Network Bridge (for VM networking)
```bash
# /etc/netplan/01-netcfg.yaml
network:
  version: 2
  bridges:
    br0:
      interfaces: [eth0]
      dhcp4: true
```

### CPU Pinning (for performance)
```bash
# In runner config, set:
# --cpus 4 --memory 8g

# Or in workflow:
# -machine q35,accel=kvm -cpu host -smp 4 -m 4G
```

## Security Hardening

### Runner Isolation
```bash
# Use dedicated user
sudo useradd -r -s /bin/false -G kvm,libvirt,docker github-runner

# Restrict sudo access
echo "github-runner ALL=(ALL) NOPASSWD: /usr/bin/apt-get, /usr/bin/systemctl restart libvirtd" | sudo tee /etc/sudoers.d/github-runner
```

### Firewall
```bash
sudo ufw allow 22/tcp    # SSH
sudo ufw allow 9418/tcp  # Git (if needed)
sudo ufw enable
```

### Secrets Management
Store secrets in GitHub repository settings:
- `GPG_PRIVATE_KEY` - For signing artifacts
- `GPG_PUBLIC_KEY` - For verification
- `DISCORD_WEBHOOK_URL` - Release notifications
- `SLACK_WEBHOOK_URL` - Failure notifications
- `EMAIL_SMTP_*` - Email configuration

## Monitoring

### Health Checks
```bash
# Add to crontab
*/5 * * * * /home/github-runner/check-runner.sh

# check-runner.sh
#!/bin/bash
if ! systemctl is-active --quiet actions.runner.*; then
    systemctl restart actions.runner.*
    curl -X POST "$SLACK_WEBHOOK_URL" -d '{"text":"Runner restarted"}'
fi
```

### Resource Monitoring
```bash
# Install prometheus node-exporter
sudo apt-get install -y prometheus-node-exporter
# Scrape on :9100
```

## Troubleshooting

### KVM Not Available
```bash
# Check kernel modules
lsmod | grep kvm

# Check BIOS/UEFI virtualization enabled
dmesg | grep -i kvm

# Verify CPU support
lscpu | grep -i virtualization
```

### Runner Offline
```bash
# Check logs
journalctl -u actions.runner.rustos-rustos.rust-os-kvm-runner -f

# Re-register if token expired
./config.sh remove --token NEW_TOKEN
./config.sh --url https://github.com/rustos/rustos --token NEW_TOKEN ...
```

### QEMU Permission Errors
```bash
# Fix device permissions
sudo chmod 666 /dev/kvm
# Or add udev rule
echo 'KERNEL=="kvm", GROUP="kvm", MODE="0660"' | sudo tee /etc/udev/rules.d/99-kvm.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

## CI/CD Integration

The `qemu-test.yml` workflow uses these labels:

```yaml
runs-on: [self-hosted, linux, kvm]
```

Jobs will only run on runners with ALL three labels.

## Scaling

For multiple runners:
1. Create separate users: `github-runner-1`, `github-runner-2`
2. Different `--name` and `--work` directories
3. Different label sets for specialization
4. Use GitHub runner groups for organization

## Cost Optimization

- Use spot instances for ephemeral runners
- Auto-scale with `actions/runner-controller` (Kubernetes)
- Schedule heavy jobs (ISO builds) off-peak
- Cache aggressively (cargo, qemu images)