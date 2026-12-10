"""RUSTOS QEMU acceptance harness.

Stdlib-only, cross-platform (Windows + Linux) QEMU runner that requires explicit
serial markers for boot/login(G4), runit+DHCP(G5), and real XBPS install/remove(G6).
It never treats ISO creation or a dry-run as a successful boot/install.
"""

__version__ = "0.1.0"

__all__ = ["markers", "config", "monitor", "runner", "cli"]
