#!/usr/bin/env python3
"""Self-tests for the acceptance harness using fake logs and fake QEMU.

These tests deliberately never start real QEMU and never claim guest boot success.
"""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[3]
SCRIPTS = ROOT / "scripts/qemu"
ACCEPTANCE = ROOT / "tests/qemu/acceptance"
for entry in (ROOT, SCRIPTS, ACCEPTANCE):
    if str(entry) not in sys.path:
        sys.path.insert(0, str(entry))

from rustos_qemu.config import BuiltCommand, ConfigurationError, QemuConfig, build_command
from rustos_qemu.guest import build_guest_script
from rustos_qemu.markers import compile_pattern, scan_log
from rustos_qemu.monitor import SerialMonitor
from rustos_qemu.runner import RunOptions, run_acceptance


def make_config(**overrides):
    config = QemuConfig(
        iso=Path(tempfile.gettempdir()) / "rustos-fake-acceptance.iso",
        **overrides,
    )
    return config


class FakeRunnerTests(unittest.TestCase):
    def run_fake(self, scenario, *, gate="G4", password="secret", **options):
        config = make_config()
        expected = BuiltCommand(
            [sys.executable, str(ACCEPTANCE / "fake_qemu.py"), scenario],
            "tcg",
            "qemu64",
            None,
        )
        options.setdefault("echo_serial", False)
        options.setdefault(
            "guest_script",
            build_guest_script(
                gate,
                xbps_package="test-package",
                xbps_repository="file:///isolated-test-repository",
            ),
        )
        with patch("rustos_qemu.runner.build_command", return_value=expected):
            result = run_acceptance(
                config,
                RunOptions(
                    gate=gate,
                    login_password=password,
                    **options,
                ),
                Path(tempfile.gettempdir()) / "rustos-qemu-self-test",
            )
        return result

    def test_g4_fake_success(self):
        result = self.run_fake("success")
        self.assertTrue(result.passed, result.reason)
        self.assertEqual(result.status, "passed")
        self.assertFalse(result.scan["missing"])
        self.assertFalse(result.scan["out_of_order"])
        self.assertFalse(result.scan["fatal"])
        self.assertFalse(result.scan["dry_run"])
        self.assertEqual(
            set(result.scan["matches"]),
            {"boot", "access", "shell"},
        )
        self.assertEqual(result.termination, "harness_after_required_markers")

    def test_g5_fake_success(self):
        result = self.run_fake("success", gate="G5")
        self.assertTrue(result.passed, result.reason)
        self.assertFalse(result.scan["missing"])

    def test_g6_fake_success(self):
        result = self.run_fake("success", gate="G6")
        self.assertTrue(result.passed, result.reason)
        self.assertFalse(result.scan["dry_run"])

    def test_g4_fake_missing_marker(self):
        result = self.run_fake("missing", timeout=0.6, login_timeout=0.3)
        self.assertFalse(result.passed)
        self.assertIn("timeout", result.reason)
        self.assertIn("shell", result.scan["missing"])

    def test_g4_fake_early_exit(self):
        result = self.run_fake("early", timeout=0.6)
        self.assertFalse(result.passed)
        self.assertIn("QEMU exited", result.reason)

    def test_g4_fake_fatal(self):
        result = self.run_fake("panic", timeout=0.6)
        self.assertFalse(result.passed)
        self.assertIn("kernel_panic", result.reason)
        self.assertIn("kernel_panic", result.scan["fatal"])

    def test_g6_fake_dry_run_is_rejected(self):
        result = self.run_fake("dry", gate="G6")
        self.assertFalse(result.passed)
        self.assertTrue(result.scan["dry_run"])
        self.assertIn("dry-run", result.reason)


class FakeSerialLogTests(unittest.TestCase):
    def test_g4_generic_prompt_is_not_enough(self):
        scan = scan_log(
            (ACCEPTANCE / "fixtures/g4-missing.log").read_text(),
            "G4",
        )
        self.assertFalse(scan.ok)
        self.assertIn("shell", scan.missing)

    def test_g6_dry_run_is_rejected(self):
        scan = scan_log(
            (ACCEPTANCE / "fixtures/g6-dry-run.log").read_text(),
            "G6",
        )
        self.assertFalse(scan.ok)
        self.assertTrue(scan.dry_run)

    def test_g6_real_is_accepted(self):
        scan = scan_log(
            (ACCEPTANCE / "fixtures/g6-real.log").read_text(),
            "G6",
        )
        self.assertTrue(scan.ok)
        self.assertFalse(scan.dry_run)

    def test_boot_hash_line_is_not_access_evidence(self):
        scan = scan_log(
            "Linux version fake\n#1 boot detail\nrustos login: root\nRUSTOS_QEMU_G4_SHELL_OK\n",
            "G4",
        )
        self.assertTrue(scan.ok)

    def test_initramfs_device_discovery_is_boot_evidence(self):
        scan = scan_log(
            "Found ISO device: /dev/sr0\n"
            "rustos-test login: rustos (automatic login)\n"
            "RUSTOS_QEMU_G4_SHELL_OK\n",
            "G4",
        )
        self.assertTrue(scan.ok)

    def test_nonroot_autologin_prompt_is_interaction_access(self):
        pattern = compile_pattern("interaction_access")
        self.assertIsNotNone(pattern.search("[rustos@rustos-test ~]$ "))
        self.assertIsNotNone(pattern.search("[root@rustos-test ~]# "))
        self.assertIsNone(pattern.search("rustos-test login: rustos (automatic login)"))

    def test_g4_out_of_order_is_failed(self):
        scan = scan_log(
            (ACCEPTANCE / "fixtures/out-of-order.log").read_text(),
            "G4",
        )
        self.assertFalse(scan.ok)
        self.assertIn("shell", scan.out_of_order[0])


class ConfigTests(unittest.TestCase):
    def test_tcg_refuses_cpu_host(self):
        config = make_config(qemu_binary=sys.executable, accelerator="tcg", cpu="host")
        with self.assertRaises(ConfigurationError):
            build_command(config, Path(tempfile.gettempdir()))

    def test_tcg_uses_qemu64(self):
        with tempfile.TemporaryDirectory() as directory:
            iso = Path(directory) / "fake.iso"
            iso.write_bytes(b"not bootable; command construction only")
            config = QemuConfig(
                iso=iso,
                qemu_binary=sys.executable,
                accelerator="tcg",
                firmware="bios",
            )
            built = build_command(config, Path(directory) / "artifacts")
        self.assertEqual(built.cpu, "qemu64")
        self.assertEqual(built.accelerator, "tcg")
        self.assertIn("q35,accel=tcg", built.argv)


class GuestScriptTests(unittest.TestCase):
    def test_g6_script_has_no_dry_run_text_that_serial_echo_could_match(self):
        script = build_guest_script(
            "G6",
            xbps_package="test-package",
            xbps_repository="file:///repo",
        )
        self.assertNotIn("dry-run", script.lower())
        self.assertNotIn("dryrun", script.lower())
        self.assertIn('"/tmp/rustos-qemu-xbps-$$"', script)

    def test_g6_requires_explicit_isolated_repository_and_package(self):
        with self.assertRaises(ConfigurationError):
            build_guest_script("G6")

    def test_dry_run_mode_after_success_markers_still_fails(self):
        content = (ACCEPTANCE / "fixtures/g6-real.log").read_text()
        scan = scan_log(content + "\nDry-run mode\n", "G6")
        self.assertFalse(scan.ok)
        self.assertTrue(scan.dry_run)


class CliRecordedLogTests(unittest.TestCase):
    def run_cli(self, fixture, *, gate="G4", extra=None):
        args = [
            sys.executable,
            str(SCRIPTS / "qemu_runner.py"),
            "--validate-log",
            str(ACCEPTANCE / "fixtures" / fixture),
            "--gate",
            gate,
            "--artifact-dir",
            str(Path(tempfile.gettempdir()) / "rustos-qemu-log-validation"),
        ]
        if extra:
            args.extend(extra)
        return subprocess.run(args, cwd=str(ROOT), capture_output=True, text=True)

    def test_valid_log_passes_without_qemu(self):
        proc = self.run_cli("g6-real.log", gate="G6")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("recorded-log validation only", proc.stdout)
        summary = json.loads(Path(tempfile.gettempdir()).joinpath("rustos-qemu-log-validation", "log-validation.json").read_text())
        self.assertTrue(summary["ok"])
        self.assertFalse(summary["guest_integration_executed"])

    def test_dry_run_log_fails_without_qemu(self):
        proc = self.run_cli("g6-dry-run.log", gate="G6")
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertTrue(proc.stdout or proc.stderr)

    def test_missing_marker_log_fails_without_qemu(self):
        proc = self.run_cli("g4-missing.log", gate="G4")
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertIn("FAIL recorded-log validation", proc.stderr)


if __name__ == "__main__":
    unittest.main()
