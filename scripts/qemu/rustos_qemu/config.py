"""QEMU configuration and safe command construction."""

from __future__ import annotations

import os
import platform
import shutil
from dataclasses import dataclass, field
from pathlib import Path
from typing import Optional, Sequence


class ConfigurationError(ValueError):
    """An input artifact or QEMU option is missing or unsafe."""


@dataclass
class QemuConfig:
    iso: Path
    firmware: str = "uefi"
    qemu_binary: str = "qemu-system-x86_64"
    bios_path: Optional[Path] = None
    ovmf_code: Optional[Path] = None
    ovmf_vars: Optional[Path] = None
    accelerator: str = "auto"
    cpu: Optional[str] = None
    machine: str = "q35"
    memory: str = "2G"
    cpus: int = 2
    network_device: str = "virtio-net-pci"
    extra_args: Sequence[str] = field(default_factory=tuple)

    def normalized(self) -> "QemuConfig":
        self.firmware = self.firmware.lower()
        self.accelerator = self.accelerator.lower()
        self.iso = Path(self.iso)
        if self.firmware == "uefi":
            self.ovmf_code, self.ovmf_vars = discover_ovmf(
                self.ovmf_code, self.ovmf_vars
            )
        return self


@dataclass(frozen=True)
class BuiltCommand:
    argv: tuple[str, ...]
    accelerator: str
    cpu: str
    ovmf_vars_copy: Optional[Path]


OVMF_CODE_CANDIDATES = (
    "/usr/share/OVMF/OVMF_CODE.fd",
    "/usr/share/OVMF/OVMF_CODE_4M.fd",
    "/usr/share/edk2/x64/OVMF_CODE.fd",
    "/usr/share/edk2-ovmf/x64/OVMF_CODE.fd",
    "C:/Program Files/qemu/share/qemu/OVMF_CODE.fd",
)
OVMF_VARS_CANDIDATES = (
    "/usr/share/OVMF/OVMF_VARS.fd",
    "/usr/share/OVMF/OVMF_VARS_4M.fd",
    "/usr/share/edk2/x64/OVMF_VARS.fd",
    "/usr/share/edk2-ovmf/x64/OVMF_VARS.fd",
    "C:/Program Files/qemu/share/qemu/OVMF_VARS.fd",
)


def _first_existing(explicit: Optional[Path], candidates: Sequence[str]) -> Optional[Path]:
    if explicit:
        return Path(explicit)
    for candidate in candidates:
        path = Path(candidate)
        if path.is_file():
            return path
    return None


def discover_ovmf(
    code: Optional[Path], vars_path: Optional[Path]
) -> tuple[Optional[Path], Optional[Path]]:
    return (
        _first_existing(code, OVMF_CODE_CANDIDATES),
        _first_existing(vars_path, OVMF_VARS_CANDIDATES),
    )


def resolve_accelerator(requested: str) -> str:
    requested = requested.lower()
    supported = {"auto", "tcg", "kvm", "whpx", "hvf"}
    if requested not in supported:
        raise ConfigurationError(
            f"unsupported accelerator {requested!r}; choose {', '.join(sorted(supported))}"
        )
    if requested != "auto":
        return requested
    if platform.system() == "Linux" and os.access("/dev/kvm", os.R_OK | os.W_OK):
        return "kvm"
    # TCG is the only portable auto fallback. WHPX/HVF can be requested explicitly
    # after the host feature has been enabled.
    return "tcg"


def _executable(name: str) -> str:
    path = Path(name)
    if path.is_file():
        return str(path.resolve())
    resolved = shutil.which(name)
    if resolved:
        return resolved
    raise ConfigurationError(f"QEMU executable not found: {name}")


def _required_file(path: Optional[Path], label: str) -> Path:
    if path is None:
        raise ConfigurationError(f"{label} is required")
    resolved = Path(path).expanduser().resolve()
    if not resolved.is_file():
        raise ConfigurationError(f"{label} not found: {resolved}")
    return resolved


def _drive_path(path: Path) -> str:
    # QEMU's keyval syntax escapes a literal comma by doubling it.
    return str(path).replace(",", ",,")


def _check_extra_args(args: Sequence[str]) -> None:
    forbidden = {
        "-serial",
        "-monitor",
        "-display",
        "-nographic",
        "-daemonize",
        "-incoming",
    }
    for arg in args:
        option = arg.split("=", 1)[0]
        if option in forbidden:
            raise ConfigurationError(
                f"--qemu-arg {option} conflicts with serial capture/process supervision"
            )


def build_command(config: QemuConfig, artifact_dir: Path) -> BuiltCommand:
    """Validate artifacts and build a command with serial on stdin/stdout."""
    config.normalized()
    if config.firmware not in {"bios", "uefi"}:
        raise ConfigurationError("firmware must be bios or uefi")
    if config.cpus < 1:
        raise ConfigurationError("CPU count must be at least one")
    if not config.memory.strip():
        raise ConfigurationError("memory must not be empty")
    if "accel=" in config.machine:
        raise ConfigurationError("use --accel instead of embedding accel= in --machine")
    _check_extra_args(config.extra_args)

    iso = _required_file(config.iso, "ISO")
    executable = _executable(config.qemu_binary)
    accelerator = resolve_accelerator(config.accelerator)
    cpu = config.cpu or ("host" if accelerator in {"kvm", "whpx", "hvf"} else "qemu64")
    if accelerator == "tcg" and cpu == "host":
        raise ConfigurationError("-cpu host is invalid with TCG; use --cpu qemu64 or KVM/WHPX")

    artifact_dir.mkdir(parents=True, exist_ok=True)
    argv: list[str] = [
        executable,
        "-name",
        f"rustos-acceptance-{config.firmware}",
        "-machine",
        f"{config.machine},accel={accelerator}",
        "-cpu",
        cpu,
        "-m",
        config.memory,
        "-smp",
        str(config.cpus),
        "-display",
        "none",
        "-serial",
        "stdio",
        "-monitor",
        "none",
        "-no-reboot",
        "-boot",
        "once=d,menu=off",
    ]

    vars_copy: Optional[Path] = None
    if config.firmware == "uefi":
        code = _required_file(config.ovmf_code, "OVMF code firmware (--ovmf-code)")
        vars_path = _required_file(config.ovmf_vars, "OVMF variable store (--ovmf-vars)")
        vars_copy = artifact_dir / "OVMF_VARS.fd"
        shutil.copyfile(vars_path, vars_copy)
        argv.extend(
            [
                "-drive",
                f"if=pflash,format=raw,readonly=on,file={_drive_path(code)}",
                "-drive",
                f"if=pflash,format=raw,file={_drive_path(vars_copy)}",
            ]
        )
    elif config.bios_path:
        bios = _required_file(config.bios_path, "BIOS firmware")
        argv.extend(["-bios", str(bios)])

    argv.extend(
        [
            "-drive",
            f"file={_drive_path(iso)},media=cdrom,readonly=on",
            "-netdev",
            "user,id=rustosnet",
            "-device",
            f"{config.network_device},netdev=rustosnet",
        ]
    )
    argv.extend(config.extra_args)
    return BuiltCommand(tuple(argv), accelerator, cpu, vars_copy)
