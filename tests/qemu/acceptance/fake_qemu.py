#!/usr/bin/env python3
"""Small fake serial guest used only by harness unit tests."""
from __future__ import annotations

import sys


def emit(text: str) -> None:
    sys.stdout.buffer.write(text.encode())
    sys.stdout.buffer.flush()


def main() -> int:
    scenario = sys.argv[1] if len(sys.argv) > 1 else "success"
    if scenario == "early":
        emit("Linux version fake\r\n")
        return 0
    if scenario == "panic":
        emit("Linux version fake\r\nKernel panic - not syncing\r\n")
        return 1
    if scenario == "dry":
        emit("Linux version fake\r\nxbps-install --dry-run enabled\r\n")
    else:
        emit("Linux version fake\r\n")
    emit("root login: ")
    while True:
        raw = bytearray()
        while True:
            char = sys.stdin.buffer.read(1)
            if not char:
                return 0
            if char in (b"\r", b"\n"):
                break
            raw.extend(char)
        line = raw.decode("utf-8", "replace").strip()
        if line != "secret":
            emit("\r\n" + line + "\r\n")
        if line == "root":
            if scenario == "passwordless":
                emit("\r\nroot@fake:~# ")
            else:
                emit("\r\nPassword: ")
        elif line == "secret":
            emit("\r\nroot@fake:~# ")
        elif line.startswith("_rq_marker ") and scenario != "missing":
            token = line.split(" ", 1)[1]
            emit("\r\nRUSTOS_QEMU_" + token + "\r\n")
        elif line == "bad-password":
            emit("\r\nPassword: ")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
