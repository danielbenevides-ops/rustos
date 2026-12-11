"""Interactive guest acceptance run and machine-readable result generation."""

from __future__ import annotations

import json
import time
from dataclasses import dataclass, field
from datetime import datetime, timezone
from pathlib import Path
from typing import Mapping, Optional

from .config import BuiltCommand, QemuConfig, build_command
from .markers import (
    FATAL_PATTERNS,
    GATE_STAGES,
    compile_pattern,
    scan_log,
)
from .monitor import Observation, SerialMonitor


@dataclass
class RunOptions:
    gate: str = "G4"
    timeout: float = 300.0
    login_timeout: float = 45.0
    login_username: str = "root"
    login_password: Optional[str] = None
    guest_script: str = "_rq_marker() { printf 'RUSTOS_QEMU_%s\\n' \"$1\"; }\n_rq_marker G4_SHELL_OK"
    marker_overrides: Mapping[str, str] = field(default_factory=dict)
    echo_serial: bool = True


@dataclass
class AcceptanceResult:
    status: str
    reason: str
    gate: str
    firmware: str
    artifact_dir: Path
    started_at: str
    duration_seconds: float = 0.0
    command: tuple[str, ...] = ()
    accelerator: str = ""
    qemu_pid: Optional[int] = None
    qemu_returncode: Optional[int] = None
    termination: str = "not_started"
    scan: dict = field(default_factory=dict)

    @property
    def passed(self) -> bool:
        return self.status == "passed"

    def as_dict(self) -> dict:
        return {
            "schema_version": 1,
            "kind": "qemu_guest_acceptance",
            "status": self.status,
            "passed": self.passed,
            "reason": self.reason,
            "gate": self.gate,
            "firmware": self.firmware,
            "started_at": self.started_at,
            "duration_seconds": round(self.duration_seconds, 3),
            "command": list(self.command),
            "accelerator": self.accelerator,
            "qemu_pid": self.qemu_pid,
            "qemu_returncode": self.qemu_returncode,
            "termination": self.termination,
            "serial_log": str(self.artifact_dir / "serial.log"),
            "scan": self.scan,
        }


class _RunFailure(RuntimeError):
    pass


def _scan_failure(scan) -> str:
    if scan.fatal:
        return "fatal serial marker(s): " + ", ".join(scan.fatal)
    if scan.dry_run:
        return "dry-run output is forbidden for G6 real install/remove validation"
    if scan.out_of_order:
        return "marker ordering violation: " + "; ".join(scan.out_of_order)
    if scan.missing:
        return "missing required ordered marker(s): " + ", ".join(scan.missing)
    return "acceptance failed"


def run_acceptance(
    config: QemuConfig,
    options: RunOptions,
    artifact_dir: Path,
) -> AcceptanceResult:
    """Run one firmware/gate combination. This function never reports a dry run."""
    artifact_dir.mkdir(parents=True, exist_ok=True)
    if options.timeout <= 0 or options.login_timeout <= 0:
        raise ValueError("timeout and login timeout must be positive")
    options.gate = options.gate.upper()
    if options.gate not in GATE_STAGES:
        raise ValueError("gate must be G4, G5, or G6")

    built: BuiltCommand = build_command(config, artifact_dir)
    result = AcceptanceResult(
        status="failed",
        reason="run did not complete",
        gate=options.gate,
        firmware=config.firmware,
        artifact_dir=artifact_dir,
        started_at=datetime.now(timezone.utc).isoformat(),
        command=built.argv,
        accelerator=built.accelerator,
    )
    monitor = SerialMonitor(
        built.argv,
        artifact_dir / "serial.log",
        echo=options.echo_serial,
    )
    started = time.monotonic()
    deadline = started + options.timeout
    completed = False
    failure: Optional[str] = None

    def remaining() -> float:
        return max(0.0, deadline - time.monotonic())

    def wait(pattern_names, since=0, limit=None) -> Observation:
        patterns = {
            name: compile_pattern(name, options.marker_overrides)
            for name in (*FATAL_PATTERNS, *pattern_names)
        }
        timeout = remaining()
        if limit is not None:
            timeout = min(timeout, limit)
        observed = monitor.wait_for(patterns, since=since, timeout=timeout)
        if observed.kind == "marker" and observed.name in FATAL_PATTERNS:
            raise _RunFailure(f"fatal serial marker: {observed.name}")
        if observed.kind == "exit":
            detail = f"QEMU exited before acceptance (returncode={observed.returncode})"
            if monitor.reader_error:
                detail += f"; serial reader: {monitor.reader_error}"
            raise _RunFailure(detail)
        if observed.kind == "timeout":
            raise _RunFailure(f"timeout waiting for {', '.join(pattern_names)}")
        return observed

    try:
        monitor.start()
        result.qemu_pid = monitor.process.pid if monitor.process else None
        access = wait(("interaction_access",))
        assert access.match is not None
        cursor = access.match.end

        login_regex = compile_pattern("login_prompt", options.marker_overrides)
        if login_regex.search(access.match.excerpt):
            monitor.send_line(options.login_username)
            prompt = wait(
                ("password_prompt", "shell_prompt"),
                since=cursor,
                limit=options.login_timeout,
            )
            assert prompt.match is not None
            cursor = prompt.match.end
            if prompt.name == "password_prompt":
                if options.login_password is None:
                    raise _RunFailure(
                        "guest requested a password; set RUSTOS_QEMU_LOGIN_PASSWORD"
                    )
                monitor.send_line(options.login_password)
                shell = wait(
                    ("password_prompt", "shell_prompt"),
                    since=cursor,
                    limit=options.login_timeout,
                )
                if shell.name == "password_prompt":
                    raise _RunFailure("guest rejected the supplied login credentials")
                assert shell.match is not None
                cursor = shell.match.end

        # Small stabilization delay after shell prompt to ensure shell is fully initialized
        # before sending guest script commands (fixes G4 race condition where marker
        # was sent before shell was ready)
        time.sleep(2.0)

        elif not access.match.excerpt.endswith(("#", "$")):
            # Automatic login and boot banners can provide interaction access
            # before the shell is ready. Never inject commands into that gap.
            prompt = wait(("shell_prompt",), since=cursor, limit=options.login_timeout)
            assert prompt.match is not None
            cursor = prompt.match.end

        # Small stabilization delay after shell prompt to ensure shell is fully initialized
        # before sending guest script commands (fixes G4 race condition where marker
        # was sent before shell was ready)
        time.sleep(2.0)

        for line in options.guest_script.splitlines():
            monitor.send_line(line)
        final_marker = GATE_STAGES[options.gate][-1]
        wait((final_marker,), since=cursor)
        completed = True
        result.termination = "harness_after_required_markers"
    except _RunFailure as exc:
        failure = str(exc)
        result.termination = "harness_after_failure"
    except (BrokenPipeError, OSError) as exc:
        failure = f"serial/QEMU I/O failure: {exc}"
        result.termination = "harness_after_io_error"
    finally:
        cleanup_error: Optional[str] = None
        try:
            monitor.stop()
        except Exception as exc:
            cleanup_error = f"QEMU cleanup failed: {type(exc).__name__}: {exc}"

        # Scan after cleanup so output emitted while QEMU exits is also checked.
        scan = scan_log(monitor.text, options.gate, options.marker_overrides)
        result.scan = scan.as_dict()
        if completed and scan.ok and failure is None and cleanup_error is None:
            result.status = "passed"
            result.reason = "all required guest markers observed in order"
        else:
            result.status = "failed"
            result.reason = failure or _scan_failure(scan)
            if failure and "timeout" in failure and scan.missing:
                result.reason += "; missing: " + ", ".join(scan.missing)
            if cleanup_error:
                result.reason += "; " + cleanup_error
        result.qemu_returncode = monitor.returncode
        result.duration_seconds = time.monotonic() - started
        result_path = artifact_dir / "result.json"
        temporary = artifact_dir / "result.json.tmp"
        temporary.write_text(
            json.dumps(result.as_dict(), indent=2, sort_keys=True) + "\n",
            encoding="utf-8",
        )
        temporary.replace(result_path)
    return result
